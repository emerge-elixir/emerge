//! One leased connector. Blocking atomic commits retire the previous front before reuse.
use super::{
    core::{self, Card, prop_handle},
    handoff,
};
use drm::control::{
    self, AtomicCommitFlags, Device as _, atomic, connector, crtc, plane, property,
};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
type Properties = HashMap<String, property::Info>;

pub(super) struct Kms {
    pub card: Arc<Card>,
    connector: connector::Handle,
    crtc: crtc::Handle,
    pub plane: plane::Handle,
    pub mode: control::Mode,
    connector_props: Properties,
    crtc_props: Properties,
    plane_props: Properties,
    mode_blob: u64,
    handoff: handoff::Handoff,
    touched: bool,
    front: Option<control::framebuffer::Handle>,
}

impl Kms {
    pub fn new(card: Arc<Card>) -> Result<Self, String> {
        let resources = card.resource_handles().map_err(|e| e.to_string())?;
        let (connector, mode, crtc, _) = core::first_connected_connector(&card, &resources, None)?;
        let plane = core::find_primary_plane(&card, &resources, crtc)?;
        if !card
            .get_plane(plane)
            .map_err(|e| e.to_string())?
            .formats()
            .contains(&u32::from_le_bytes(*b"XR24"))
        {
            return Err("DRM primary plane does not support XRGB8888".into());
        }
        let connector_props = card
            .get_properties(connector)
            .and_then(|props| props.as_hashmap(card.as_ref()))
            .map_err(|e| e.to_string())?;
        let crtc_props = card
            .get_properties(crtc)
            .and_then(|props| props.as_hashmap(card.as_ref()))
            .map_err(|e| e.to_string())?;
        let plane_props = card
            .get_properties(plane)
            .and_then(|props| props.as_hashmap(card.as_ref()))
            .map_err(|e| e.to_string())?;
        let handoff = handoff::Handoff::read(&card, connector, crtc, plane, &mode)?;
        let property::Value::Blob(mode_blob) = card
            .create_property_blob(&mode)
            .map_err(|e| format!("creating DRM mode blob failed: {e}"))?
        else {
            return Err("DRM mode property is not a blob".into());
        };
        Ok(Self {
            card,
            connector,
            crtc,
            plane,
            mode,
            connector_props,
            crtc_props,
            plane_props,
            mode_blob,
            handoff,
            touched: false,
            front: None,
        })
    }

    pub fn available(&self) -> Result<bool, String> {
        let info = self
            .card
            .get_connector(self.connector, true)
            .map_err(|e| format!("checking DRM connector: {e}"))?;
        let wanted = core::mode_id(&self.mode);
        if info.state() != connector::State::Connected
            || !info.modes().iter().any(|m| core::mode_id(m) == wanted)
        {
            return Ok(false);
        }
        // A quick unplug/replug can leave the mode advertised but the leased
        // plane disabled. Without this check a static tree could stay blank.
        if let Some(front) = self.front {
            let plane = self
                .card
                .get_plane(self.plane)
                .map_err(|e| format!("checking DRM scanout: {e}"))?;
            return Ok(plane.crtc() == Some(self.crtc) && plane.framebuffer() == Some(front));
        }
        Ok(true)
    }
    pub fn refresh_handoff(&mut self) -> Result<(), String> {
        self.handoff = handoff::Handoff::read(
            &self.card,
            self.connector,
            self.crtc,
            self.plane,
            &self.mode,
        )?;
        Ok(())
    }
    pub fn initialized(&self) -> bool {
        self.front.is_some()
    }
    pub fn dimensions(&self) -> (u32, u32) {
        let (width, height) = self.mode.size();
        (u32::from(width), u32::from(height))
    }

    pub fn present(&mut self, frame: &super::Scanout, stop: &AtomicBool) -> Result<bool, String> {
        let mut req = atomic::AtomicModeReq::new();
        req.add_property(
            self.plane,
            prop_handle(&self.plane_props, "FB_ID")?,
            property::Value::Framebuffer(Some(frame.fb)),
        );
        if let Some(fd) = &frame.fence {
            use std::os::fd::AsRawFd;
            req.add_property(
                self.plane,
                prop_handle(&self.plane_props, "IN_FENCE_FD")?,
                property::Value::SignedRange(fd.as_raw_fd().into()),
            );
        }
        if !self.initialized() {
            self.handoff
                .append(&mut req, property::Value::Blob(self.mode_blob));
            req.add_property(
                self.plane,
                prop_handle(&self.plane_props, "CRTC_ID")?,
                property::Value::CRTC(Some(self.crtc)),
            );
            let (width, height) = self.dimensions();
            for (name, value) in [
                ("SRC_X", 0),
                ("SRC_Y", 0),
                ("SRC_W", u64::from(width) << 16),
                ("SRC_H", u64::from(height) << 16),
                ("CRTC_X", 0),
                ("CRTC_Y", 0),
                ("CRTC_W", u64::from(width)),
                ("CRTC_H", u64::from(height)),
            ] {
                req.add_property(
                    self.plane,
                    prop_handle(&self.plane_props, name)?,
                    property::Value::UnsignedRange(value),
                );
            }
        }
        if stop.load(Ordering::Acquire) {
            return Ok(false);
        }
        let flags = AtomicCommitFlags::empty();
        let accepted = if self.initialized() {
            self.card.atomic_commit(flags, req).map(|_| true)
        } else {
            self.handoff.commit_with(
                req,
                flags,
                |flags, req| {
                    // A rejected TEST_ONLY never takes ownership of the inherited framebuffer.
                    if !flags.contains(AtomicCommitFlags::TEST_ONLY) {
                        self.touched = true;
                    }
                    self.card.atomic_commit(flags, req)
                },
                || Ok(!stop.load(Ordering::Acquire)),
            )
        }
        .map_err(|e| format!("DRM atomic commit failed: {e}"))?;
        if accepted {
            self.front = Some(frame.fb);
        }
        Ok(accepted)
    }

    pub fn detach(&mut self) -> Result<(), String> {
        if !self.touched {
            return Ok(());
        }
        let mut req = atomic::AtomicModeReq::new();
        handoff::retire_cursors(&self.card, self.crtc, &mut req)?;
        req.add_property(
            self.plane,
            prop_handle(&self.plane_props, "FB_ID")?,
            property::Value::Framebuffer(None),
        );
        req.add_property(
            self.plane,
            prop_handle(&self.plane_props, "CRTC_ID")?,
            property::Value::CRTC(None),
        );
        req.add_property(
            self.connector,
            prop_handle(&self.connector_props, "CRTC_ID")?,
            property::Value::CRTC(None),
        );
        req.add_property(
            self.crtc,
            prop_handle(&self.crtc_props, "ACTIVE")?,
            property::Value::Boolean(false),
        );
        req.add_property(
            self.crtc,
            prop_handle(&self.crtc_props, "MODE_ID")?,
            property::Value::Blob(0),
        );
        self.card
            .atomic_commit(AtomicCommitFlags::ALLOW_MODESET, req)
            .map_err(|e| format!("DRM detach failed: {e}"))?;
        self.touched = false;
        self.front = None;
        Ok(())
    }
}

impl Drop for Kms {
    fn drop(&mut self) {
        let _ = self.card.destroy_property_blob(self.mode_blob);
    }
}

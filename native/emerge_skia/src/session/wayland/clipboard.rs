//! The seat's ordinary clipboard. Only request data on an actual paste;
//! never wait on a foreign client in the display loop or inside an editor
//! lock. Primary selection intentionally remains renderer-local.
use super::*;
use crate::tree::editor::Endpoint;
use sctk::{
    data_device_manager::{
        DataDeviceManagerState, WritePipe,
        data_device::{DataDevice, DataDeviceHandler},
        data_offer::{DataOfferHandler, DragOffer},
        data_source::{CopyPasteSource, DataSourceHandler},
    },
    reexports::calloop::{LoopHandle, PostAction, RegistrationToken},
};
use std::{
    io::{ErrorKind, Read, Write},
    os::fd::AsFd,
    sync::Weak,
};
use wayland_client::{
    globals::GlobalList,
    protocol::{
        wl_data_device::WlDataDevice, wl_data_device_manager::DndAction,
        wl_data_source::WlDataSource,
    },
};
const MIME: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];
const LIMIT: usize = u16::MAX as usize;
pub(in crate::session) enum ClipboardRequest {
    Idle,
    Copy(Arc<str>),
    Paste,
}
struct Pending {
    token: RegistrationToken,
    field: Weak<Endpoint>,
    epoch: u64,
}
#[derive(Default)]
pub(super) struct Clipboard {
    manager: Option<DataDeviceManagerState>,
    device: Option<DataDevice>,
    pub serial: Option<u32>,
    source: Option<(CopyPasteSource, Arc<str>)>,
    pending: Option<Pending>,
    writers: u8,
}
impl Clipboard {
    pub fn bind(g: &GlobalList, q: &QueueHandle<WindowApp>) -> Self {
        Self {
            manager: DataDeviceManagerState::bind(g, q).ok(),
            ..Default::default()
        }
    }
    pub fn seat(&mut self, q: &QueueHandle<WindowApp>, s: &wl_seat::WlSeat) {
        self.device = self.manager.as_ref().map(|m| m.get_data_device(q, s));
    }
    pub fn enabled(&self) -> bool {
        self.device.is_some()
    }
    fn cancel(&mut self, h: &LoopHandle<'_, WindowApp>) {
        if let Some(p) = self.pending.take() {
            h.remove(p.token);
        }
    }
    pub fn release(&mut self, h: &LoopHandle<'_, WindowApp>) {
        self.cancel(h);
        self.source = None;
        self.device = None;
        self.serial = None;
    }
}
fn nonblocking(fd: impl AsFd) -> bool {
    use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
    fcntl_getfl(&fd)
        .and_then(|f| fcntl_setfl(fd, f | OFlags::NONBLOCK))
        .is_ok()
}
impl WindowApp {
    fn paste_matches(&self) -> bool {
        self.clipboard
            .pending
            .as_ref()
            .zip(self.display.installed.as_ref())
            .and_then(|(p, i)| {
                self.display.input.field(&i.bundle).map(|(_, f)| {
                    std::ptr::eq(p.field.as_ptr(), Arc::as_ptr(f))
                        && p.epoch == f.paste_epoch()
                        && p.epoch != u64::MAX
                })
            })
            .unwrap_or(false)
    }
    pub(super) fn check_paste(&mut self) {
        if self.clipboard.pending.is_some() && !self.paste_matches() {
            self.clipboard.cancel(&self.loop_handle);
        }
    }
    fn paste(&mut self, text: &str) {
        if let Some(i) = &self.display.installed {
            let result = self
                .env
                .run(|env| self.display.input.paste(&self.owner, env, &i.bundle, text));
            self.env.clear();
            self.input_result(result);
            self.sync_text();
        }
    }
    pub(super) fn clipboard_request(&mut self) {
        let Some(request) = &mut self.display.input.clipboard else {
            return;
        };
        match std::mem::replace(request, ClipboardRequest::Idle) {
            ClipboardRequest::Idle => (),
            ClipboardRequest::Copy(text) => {
                if let Some(((m, d), serial)) = self
                    .clipboard
                    .manager
                    .as_ref()
                    .zip(self.clipboard.device.as_ref())
                    .zip(self.clipboard.serial)
                {
                    let source = m.create_copy_paste_source(&self.queue, MIME);
                    source.set_selection(d, serial);
                    self.clipboard.source = Some((source, text));
                }
            }
            ClipboardRequest::Paste => self.begin_paste(),
        }
    }
    fn begin_paste(&mut self) {
        self.clipboard.cancel(&self.loop_handle);
        if let Some((_, text)) = &self.clipboard.source {
            self.paste(&text.clone());
            return;
        }
        let Some((_, field)) = self
            .display
            .installed
            .as_ref()
            .and_then(|i| self.display.input.field(&i.bundle))
        else {
            return;
        };
        let field_ref = Arc::downgrade(field);
        let epoch = field.paste_epoch();
        let Some(offer) = self
            .clipboard
            .device
            .as_ref()
            .and_then(|d| d.data().selection_offer())
        else {
            return;
        };
        let Some(mime) = offer.with_mime_types(|types| {
            MIME.iter()
                .find_map(|m| types.iter().find(|t| t.eq_ignore_ascii_case(m)).cloned())
        }) else {
            return;
        };
        let Ok(pipe) = offer.receive(mime) else {
            return;
        };
        if !nonblocking(&pipe) {
            return;
        }
        let mut bytes = Vec::with_capacity(LIMIT);
        if let Ok(token) = self.loop_handle.insert_source(pipe, move |_, file, app| {
            let mut chunk = [0; 4096];
            let mut file = file.as_ref();
            match file.read(&mut chunk) {
                Ok(0) => {
                    if app.paste_matches()
                        && let Ok(text) = std::str::from_utf8(&bytes)
                    {
                        app.paste(text);
                    }
                }
                Ok(n) if n <= LIMIT - bytes.len() => {
                    bytes.extend_from_slice(&chunk[..n]);
                    return PostAction::Continue;
                }
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {
                    return PostAction::Continue;
                }
                Ok(_) => app.input_result(Err("clipboard paste exceeds 65535 UTF-8 bytes")),
                Err(_) => (),
            }
            app.clipboard.pending = None;
            PostAction::Remove
        }) {
            self.clipboard.pending = Some(Pending {
                token,
                field: field_ref,
                epoch,
            });
        }
    }
}
impl DataSourceHandler for WindowApp {
    fn send_request(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        s: &WlDataSource,
        mime: String,
        pipe: WritePipe,
    ) {
        let Some((_, text)) = self
            .clipboard
            .source
            .as_ref()
            .filter(|(src, _)| src.inner() == s)
        else {
            return;
        };
        if !MIME.contains(&mime.as_str()) || self.clipboard.writers == 2 || !nonblocking(&pipe) {
            return;
        }
        let text = text.clone();
        let mut offset = 0;
        if self
            .loop_handle
            .insert_source(pipe, move |_, file, app| {
                let mut f = file.as_ref();
                match f.write(&text.as_bytes()[offset..]) {
                    Ok(n) if n > 0 => {
                        offset += n;
                        if offset < text.len() {
                            return PostAction::Continue;
                        }
                    }
                    Err(e)
                        if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) =>
                    {
                        return PostAction::Continue;
                    }
                    _ => (),
                }
                app.clipboard.writers -= 1;
                PostAction::Remove
            })
            .is_ok()
        {
            self.clipboard.writers += 1;
        }
    }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, s: &WlDataSource) {
        if self
            .clipboard
            .source
            .as_ref()
            .is_some_and(|(src, _)| src.inner() == s)
        {
            self.clipboard.source = None;
        }
    }
    fn accept_mime(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataSource,
        _: Option<String>,
    ) {
    }
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}
impl DataOfferHandler for WindowApp {
    fn source_actions(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &mut DragOffer,
        _: DndAction,
    ) {
    }
    fn selected_action(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &mut DragOffer,
        _: DndAction,
    ) {
    }
}
impl DataDeviceHandler for WindowApp {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataDevice,
        _: f64,
        _: f64,
        _: &wl_surface::WlSurface,
    ) {
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, _: f64, _: f64) {}
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
}
sctk::delegate_data_device!(WindowApp);

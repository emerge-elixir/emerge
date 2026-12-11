//! Duplicate descriptor FDs while the submitting term roots the lease. A
//! direct GPU import also roots its abandonment guard through GPU retirement.
use rustler::Env;
use video_interop::{Frame, FrameDescriptor, Lease, OwnedFrame};
rustler::atoms! {video_interop_release}
pub(super) fn prepare(
    frame: Frame<'_>,
) -> Result<(Lease<'_>, Option<video_interop::Format>, OwnedFrame), String> {
    let lease = frame.lease.ok_or("borrowed video requires a lease")?;
    let descriptor = FrameDescriptor {
        coded_width: frame.coded_width,
        coded_height: frame.coded_height,
        visible_rect: frame.visible_rect,
        storage: frame.storage,
        acquire_sync: frame.acquire_sync,
    };
    Ok((
        lease,
        frame.format,
        descriptor.duplicate_cloexec().map_err(|e| e.to_string())?,
    ))
}
pub(super) fn release(env: Env, lease: Lease) -> Result<(), String> {
    env.send(
        &lease.owner,
        (video_interop_release(), lease.token, lease.holder),
    )
    .map_err(|_| "video lease owner is gone".into())
}

#[cfg(all(
    target_os = "linux",
    any(
        all(feature = "wayland", feature = "vulkan"),
        all(feature = "opengl", any(feature = "wayland", feature = "drm"))
    )
))]
pub(super) struct Holder {
    env: rustler::OwnedEnv,
    owner: rustler::LocalPid,
    msg: rustler::env::SavedTerm,
}
#[cfg(all(
    target_os = "linux",
    any(
        all(feature = "wayland", feature = "vulkan"),
        all(feature = "opengl", any(feature = "wayland", feature = "drm"))
    )
))]
impl Holder {
    pub fn new(lease: &Lease) -> Self {
        let env = rustler::OwnedEnv::new();
        let _ = env.save(lease.abandonment_guard);
        let msg = env.save((video_interop_release(), lease.token, lease.holder));
        Self {
            env,
            owner: lease.owner,
            msg,
        }
    }
    pub fn release(mut self) -> bool {
        self.env
            .send_and_clear(&self.owner, |e| self.msg.load(e))
            .is_ok()
    }
}

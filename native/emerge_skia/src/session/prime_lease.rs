//! The relay explicitly closes its guard dispatcher after LeaseOwner drains.
//! Even abrupt death of the relay must not drop a running dispatcher or block
//! a BEAM resource destructor on a join.
use super::*;
use rustler::{Encoder, Reference};
use video_interop::{AbandonmentGuard, ReleaseDispatcher};
rustler::atoms! {timeout,dispatcher_close_failed}
struct DispatcherHandle(Mutex<Option<ResourceArc<ReleaseDispatcher>>>);
#[rustler::resource_impl]
impl Resource for DispatcherHandle {}
impl DispatcherHandle {
    fn current(&self) -> Option<ResourceArc<ReleaseDispatcher>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}
impl Drop for DispatcherHandle {
    fn drop(&mut self) {
        let Some(dispatcher) = self.0.get_mut().unwrap_or_else(|e| e.into_inner()).take() else {
            return;
        };
        // If a worker cannot even be spawned, quarantine the dispatcher rather
        // than destroy a running worker. Ordinary, joined shutdown does not spawn.
        let mut guard = std::mem::ManuallyDrop::new(dispatcher);
        let _ = std::thread::Builder::new()
            .name("emerge-prime-cleanup".into())
            .spawn(move || {
                loop {
                    match guard.close_and_join(Duration::from_secs(2)) {
                        Ok(()) => {
                            unsafe { std::mem::ManuallyDrop::drop(&mut guard) };
                            break;
                        }
                        Err(e) if e.to_string().contains("timed out") => continue,
                        Err(_) => break, // unproven, keep quarantined
                    }
                }
            });
    }
}
#[rustler::nif(schedule = "DirtyIo")]
fn headless_prime_release_dispatcher_new() -> Result<ResourceArc<DispatcherHandle>, String> {
    ReleaseDispatcher::start("emerge-prime-release")
        .map(|d| ResourceArc::new(DispatcherHandle(Mutex::new(Some(d)))))
        .map_err(|e| e.to_string())
}
#[rustler::nif(schedule = "DirtyIo")]
fn headless_prime_release_dispatcher_close(env: Env, h: ResourceArc<DispatcherHandle>) -> Term {
    let Some(d) = h.current() else {
        return atoms::ok().encode(env);
    };
    match d.close_and_join(Duration::from_secs(2)) {
        Ok(()) => {
            h.0.lock().unwrap_or_else(|e| e.into_inner()).take();
            atoms::ok().encode(env)
        }
        Err(e) => {
            let e = e.to_string();
            (
                error(),
                (
                    if e.contains("timed out") {
                        timeout()
                    } else {
                        dispatcher_close_failed()
                    },
                    e,
                ),
            )
                .encode(env)
        }
    }
}
#[rustler::nif]
fn headless_prime_abandonment_guard_new<'a>(
    owner: LocalPid,
    token: Term<'a>,
    holder: Reference<'a>,
    h: ResourceArc<DispatcherHandle>,
) -> Result<ResourceArc<AbandonmentGuard>, String> {
    video_interop::new_abandonment_guard(
        h.current().ok_or("PRIME dispatcher closed")?,
        owner,
        token,
        holder,
    )
    .map_err(|e| e.to_string())
}
#[rustler::nif(name = "video_interop_abandonment_guard?")]
fn guard(t: Term) -> bool {
    video_interop::is_abandonment_guard_resource(t)
}

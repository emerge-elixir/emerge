use crate::{
    cursor::{CursorState, SharedCursorState},
    drm_input::{DrmInput, EventMsg, InputGate},
    linux_wait::EventFd,
};
use crossbeam_channel::{Receiver, Sender, bounded};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};
/// Independent stop wake: join the physical input owner even on startup failure
/// or unwind, before releasing the output lease.
pub(super) struct Input {
    pub events: Receiver<EventMsg>,
    pub cursor: Arc<SharedCursorState>,
    stop: Arc<AtomicBool>,
    wake: EventFd,
    thread: Option<JoinHandle<()>>,
}
impl Input {
    pub fn start(size: (u32, u32), ping: Sender<()>, log: bool) -> Result<Self, String> {
        let wake = EventFd::new().map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, events) = bounded(256);
        let cursor = Arc::new(SharedCursorState::new(CursorState {
            pos: (0., 0.),
            visible: false,
        }));
        let s = stop.clone();
        let w = wake.clone();
        let c = cursor.clone();
        let thread = std::thread::Builder::new()
            .name("emerge-drm-input".into())
            .spawn(move || {
                let mut input = DrmInput::new(
                    size,
                    bounded(1).1,
                    tx,
                    c,
                    s,
                    InputGate::new(Arc::new(AtomicBool::new(true)), ping),
                    w,
                    log,
                    Default::default(),
                );
                input.run()
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            events,
            cursor,
            stop,
            wake,
            thread: Some(thread),
        })
    }
}
impl Drop for Input {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.wake.signal();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

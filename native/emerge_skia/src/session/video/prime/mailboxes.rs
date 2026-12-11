//! Only ready targets are queued. Replacing pending work preserves the
//! target's turn; a target submitting during its read joins the tail again.
pub(super) trait Skip {
    fn skip(self);
}
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Condvar, Mutex},
};

struct Pending<J> {
    next_turn: u64,
    turns: HashMap<Arc<str>, u64>,
    ordered: BTreeMap<u64, (Arc<str>, J)>,
}
pub(super) struct Mailboxes<J> {
    state: Mutex<Option<Pending<J>>>,
    wake: Condvar,
}
impl<J> Default for Mailboxes<J> {
    fn default() -> Self {
        Self {
            state: Mutex::new(Some(Pending {
                next_turn: 0,
                turns: HashMap::new(),
                ordered: BTreeMap::new(),
            })),
            wake: Condvar::new(),
        }
    }
}
impl<J: Skip> Mailboxes<J> {
    // Called in admission-ticket order for this target under the registry lock.
    pub fn submit(&self, name: Arc<str>, job: J) -> Result<(), &'static str> {
        let mut state = self.state.lock().unwrap();
        let p = state.as_mut().ok_or("DMA-BUF reader stopped")?;
        if let Some(turn) = p.turns.get(&name) {
            let (_, slot) = p.ordered.get_mut(turn).unwrap();
            std::mem::replace(slot, job).skip();
        } else {
            let turn = p.next_turn;
            p.next_turn += 1;
            p.turns.insert(name.clone(), turn);
            p.ordered.insert(turn, (name, job));
            self.wake.notify_one();
        }
        Ok(())
    }
    pub fn retire(&self, name: &str) {
        let mut state = self.state.lock().unwrap();
        if let Some(p) = state.as_mut()
            && let Some(turn) = p.turns.remove(name)
        {
            p.ordered.remove(&turn).unwrap().1.skip();
        }
    }
    #[cfg(any(feature = "opengl", all(feature = "wayland", feature = "vulkan")))]
    pub fn pop(&self) -> Option<J> {
        let mut state = self.state.lock().unwrap();
        let p = state.as_mut()?;
        let (_, (name, job)) = p.ordered.pop_first()?;
        p.turns.remove(&name);
        Some(job)
    }
    #[cfg(any(test, all(feature = "drm", feature = "vulkan")))]
    pub fn next(&self) -> Option<J> {
        let mut state = self.state.lock().unwrap();
        loop {
            let p = state.as_mut()?;
            if let Some((_, (name, job))) = p.ordered.pop_first() {
                p.turns.remove(&name);
                return Some(job);
            }
            state = self.wake.wait(state).unwrap();
        }
    }
    pub fn close(&self) {
        self.state.lock().unwrap().take(); // disconnect waiting replies even if Ports survive
        self.wake.notify_one();
    }
}

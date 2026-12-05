//! The display edits the endpoint of the *installed* field. A real declaration
//! replacement gets a new endpoint, so late input can never rewrite it. The
//! layout owner copies the latest text into its own buffer, and readers replay
//! ordinary immutable glyphs. No strings or timers on passive nodes.
use super::*;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

// The value must still be echoable through the existing u16 UTF-8 wire field.
// Fund both glyph generations and the output banks for worst-case ASCII.
pub(super) const LIMIT: usize = u16::MAX as usize;
mod receipts;
const ENDPOINT_CHARGE: usize = 2 * (LIMIT + 1) + 1024;
pub(super) const RESIDENT: usize = ENDPOINT_CHARGE + receipts::CHARGE;
type Link = Option<(Attachment, Arc<Endpoint>)>;
struct Prediction {
    value: String,
    sequence: u64,
    queued: bool,
    next: Link,
}
pub(crate) struct Endpoint {
    history: Option<Arc<receipts::History>>,
    state: Mutex<Prediction>,
    _grant: storage::Grant,
}
pub(super) struct Mounted {
    pub input: Arc<Endpoint>,
    pub value: String,
}
impl Mounted {
    pub fn prepare(
        value: &str,
        fresh: bool,
        allowance: &mut storage::Allowance,
    ) -> Result<Self, String> {
        let grant = allowance.reserve(ENDPOINT_CHARGE)?;
        // A replacement may be prepared several publications ahead of layout.
        // Bind it to the surviving occurrence's history only at installation.
        let history = fresh
            .then(|| receipts::History::new(allowance))
            .transpose()?;
        let buffer = || {
            let mut b = String::with_capacity(LIMIT);
            b.push_str(value);
            b
        };
        Ok(Self {
            value: buffer(),
            input: Arc::new(Endpoint {
                _grant: grant,
                history,
                state: Mutex::new(Prediction {
                    value: buffer(),
                    sequence: 0,
                    queued: false,
                    next: None,
                }),
            }),
        })
    }
    pub fn replaces(&mut self, old: &Self, now: Instant) -> bool {
        let history = old.input.history.as_ref().expect("installed history");
        if history.consume(&self.value, now) {
            return false;
        }
        Arc::get_mut(&mut self.input)
            .expect("uninstalled replacement")
            .history = Some(history.clone());
        true
    }
}
#[derive(Default)]
struct Pending {
    head: Link,
    focus: Option<Option<Attachment>>,
}
#[derive(Default)]
pub(crate) struct Inbox(Mutex<Pending>);
impl Inbox {
    pub fn focus(&self, key: Option<Attachment>) {
        self.0.lock().unwrap().focus = Some(key);
    }
    pub fn append(
        &self,
        key: Attachment,
        field: &Arc<Endpoint>,
        text: &str,
        now: Instant,
        emit: bool,
        send: impl FnOnce(&str),
    ) -> Result<bool, &'static str> {
        let chars = || {
            text.chars().filter_map(|ch| match ch {
                '\r' | '\n' | '\t' => Some(' '),
                _ if ch.is_control() => None,
                _ => Some(ch),
            })
        };
        let bytes = chars().map(char::len_utf8).sum::<usize>();
        let mut p = field.state.lock().unwrap();
        if bytes == 0 {
            return Ok(false);
        }
        if bytes > LIMIT - p.value.len() {
            return Err("single-line value exceeds 65535 UTF-8 bytes");
        }
        let old = p.value.len();
        p.value.extend(chars());
        if emit {
            match field
                .history
                .as_ref()
                .expect("installed history")
                .record(p.sequence, &p.value, now)
            {
                Ok(sequence) => p.sequence = sequence,
                Err(why) => {
                    p.value.truncate(old);
                    return Err(why);
                }
            }
            send(&p.value);
        }
        drop(p);
        // Only the display produces; hold the list lock only to link an
        // endpoint, never during BEAM sends or shaping. No per-event queue.
        let mut pending = self.0.lock().unwrap();
        let mut p = field.state.lock().unwrap();
        if !p.queued {
            p.queued = true;
            p.next = pending.head.replace((key, field.clone()));
        }
        Ok(true)
    }
    pub fn collect(&self, t: &mut Tree) -> bool {
        let Pending { mut head, focus } = std::mem::take(&mut *self.0.lock().unwrap());
        let mut changed = false;
        while let Some((key, field)) = head {
            let mut p = field.state.lock().unwrap();
            p.queued = false;
            head = p.next.take();
            if let Some(v) = t.elements.editors.get_mut(&key.0)
                && Arc::ptr_eq(&v.input, &field)
                && v.value != p.value
            {
                v.value.clear();
                v.value.push_str(&p.value);
                drop(p);
                t.layers.text_changed(key.0, &t.elements);
                changed = true;
            }
        }
        if let Some(next) = focus
            && t.elements.editor_focus != next
        {
            let old = std::mem::replace(&mut t.elements.editor_focus, next);
            for k in [old, next].into_iter().flatten().map(|k| k.0) {
                if t.elements.editors.contains_key(&k) {
                    t.layers
                        .invalidate_composition(k, t.elements.depth(k), paint::Outputs::Draw);
                    changed = true;
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_field_rejects_the_whole_commit_and_only_live_sent_prefixes_are_echoes() {
        let mut allowance = storage::Quota::detached_inline().allowance();
        let field = Mounted::prepare(&"a".repeat(LIMIT - 3), true, &mut allowance).unwrap();
        let key = Attachment(Key::default(), 0);
        let now = Instant::now();
        let inbox = Inbox::default();
        let append = |s, emit| inbox.append(key, &field.input, s, now, emit, |_| assert!(emit));
        assert!(append("😊", true).is_err());
        assert!(append("x", false).unwrap());
        assert!(append("yz", true).unwrap());
        assert!(append("q", true).is_err());
        let value = field.input.state.lock().unwrap().value.clone();
        assert_eq!(value.len(), LIMIT);
        assert!(value.ends_with("xyz"));
        let history = field.input.history.as_ref().unwrap();
        assert!(!history.consume(&value[..LIMIT - 2], now)); // unsent prefix
        assert!(history.consume(&value, now));
        assert!(!history.consume(&value, now));
    }
}

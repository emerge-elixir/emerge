//! The display edits the endpoint of the *installed* field. A real declaration
//! replacement gets a new endpoint, so late input can never rewrite it. The
//! layout owner copies the latest text into its own buffer, and readers replay
//! immutable text and pen data. No strings or timers on passive nodes.
use super::*;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

// Maximum expanded run. Larger single-line values remain fully editable
// and use their immutable UTF-8 image instead of per-scalar reader arrays.
pub(super) const INLINE: usize = 256;
// The value must still be echoable through the existing u16 UTF-8 wire field.
pub(super) const LIMIT: usize = u16::MAX as usize;
mod commands;
mod composition;
pub(crate) use composition::ImeBatch;
pub(super) use composition::Marked;
mod receipts;
mod selection;
pub(super) use commands::Shelf;
pub(crate) use commands::{Command, Motion};
pub(crate) use selection::Pick;
pub(super) use selection::Selection;
const ENDPOINT_CHARGE: usize = 3 * (LIMIT + 1) + composition::MAX_CONTEXT + 4096 + 1024;
pub(super) const RESIDENT: usize = ENDPOINT_CHARGE + receipts::CHARGE;
type Link = Option<(Attachment, Arc<Endpoint>)>;
struct Prediction {
    #[cfg(all(feature = "wayland", target_os = "linux"))]
    paste_epoch: u64,
    composing: composition::Preedit,
    defer_reveal: bool,
    lines: Option<multiline::Predicted>,
    value: String,
    sequence: u64,
    selection: Selection,
    scalars: usize,
    revision: u64,
    scratch: String,
    queued: bool,
    next: Link,
}
pub(crate) struct Endpoint {
    history: Option<Arc<receipts::History>>,
    state: Mutex<Prediction>,
    multiline: bool,
    shelf: Shelf,
    _grant: storage::Grant,
}
impl Endpoint {
    pub(crate) fn composing(&self) -> bool {
        !self.state.lock().unwrap().composing.text.is_empty()
    }
    pub(crate) fn multiline(&self) -> bool {
        self.multiline
    }
}
pub(super) struct Mounted {
    pub marked: Option<Marked>,
    pub input: Arc<Endpoint>,
    pub value: String,
    pub selection: Selection,
    pub reveal: std::cell::Cell<f32>,
    pub defer_reveal: bool,
    pub geometry: std::cell::Cell<Option<multiline::Basis>>,
    pub wrap: Option<std::cell::RefCell<multiline::Cache>>,
    pub revision: u64,
}
impl Layers {
    // A scroll gesture must not reassert the old caret. Only a new edit,
    // selection, focus or layout change asks to bring it back into view.
    pub(super) fn reveal_field(&mut self, e: &Elements, k: Key) {
        if e.attrs[k].scroll.port()
            && let Some(cache) = e.editors.get(&k).and_then(|v| v.wrap.as_ref())
        {
            cache.borrow_mut().reveal_pending = true;
            self.enqueue(Pass::PaintContext, k, e);
        }
    }
}
impl Mounted {
    pub fn vertical_offset(&self) -> f32 {
        if self.wrap.is_some() {
            self.reveal.get()
        } else {
            0.
        }
    }
    pub fn prepare(
        value: &str,
        fresh: bool,
        multi: bool,
        shelf: &Shelf,
        allowance: &mut storage::Allowance,
    ) -> Result<Self, String> {
        let grant =
            allowance.reserve(ENDPOINT_CHARGE + if multi { multiline::CACHE_BYTES } else { 0 })?;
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
        let selection = Selection::at(value.chars().count());
        Ok(Self {
            marked: None,
            selection,
            wrap: multi
                .then(multiline::Cache::new)
                .transpose()?
                .map(std::cell::RefCell::new),
            reveal: Default::default(),
            defer_reveal: false,
            geometry: Default::default(),
            revision: 0,
            value: buffer(),
            input: Arc::new(Endpoint {
                _grant: grant,
                multiline: multi,
                shelf: shelf.clone(),
                history,
                state: Mutex::new(Prediction {
                    #[cfg(all(feature = "wayland", target_os = "linux"))]
                    paste_epoch: 0,
                    composing: Default::default(),
                    defer_reveal: false,
                    lines: multi.then(multiline::Predicted::new).transpose()?,
                    value: buffer(),
                    sequence: 0,
                    scalars: selection.cursor,
                    revision: 0,
                    selection,
                    scratch: String::with_capacity(LIMIT),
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
        let old_sel = old.input.state.lock().unwrap().selection;
        let len = self.selection.cursor;
        self.selection = Selection {
            cursor: old_sel.cursor.min(len),
            anchor: old_sel.anchor.min(len),
        };
        let input = Arc::get_mut(&mut self.input).expect("uninstalled replacement");
        input.history = Some(history.clone());
        input.state.get_mut().unwrap().selection = self.selection;
        true
    }
}
pub(crate) struct Note<'a, F> {
    pub field: &'a Arc<Endpoint>,
    pub now: Instant,
    pub emit: bool,
    pub send: F,
}
impl Prediction {
    fn splice(
        &mut self,
        r: std::ops::Range<usize>,
        text: &str,
        note: Note<'_, impl FnOnce(&str)>,
    ) -> Result<bool, &'static str> {
        let chars = || composition::normalized(text, note.field.multiline);
        let at_end = r.start == self.scalars;
        let end = self.value.len();
        let bytes = if at_end {
            end..end
        } else {
            selection::bytes(&self.value, r.clone())
        };
        let (added, add) = chars().fold((0, 0), |(n, b), c| (n + 1, b + c.len_utf8()));
        if self.value.len() - bytes.len() + add > LIMIT {
            return Err(if note.field.multiline {
                "multiline value exceeds 65535 UTF-8 bytes"
            } else {
                "single-line value exceeds 65535 UTF-8 bytes"
            });
        }
        if add == 0 && bytes.is_empty() {
            return Ok(false);
        }
        let rev = self
            .revision
            .checked_add(1)
            .ok_or("editor revision exhausted")?;
        if at_end {
            self.value.extend(chars());
            if note.emit {
                match note.field.history.as_ref().unwrap().record(
                    self.sequence,
                    &self.value,
                    note.now,
                ) {
                    Ok(seq) => self.sequence = seq,
                    Err(why) => {
                        self.value.truncate(end);
                        return Err(why);
                    }
                }
                (note.send)(&self.value);
            }
            self.scalars += added;
            self.selection = Selection::at(self.scalars);
            self.revision = rev;
            return Ok(true);
        }
        self.scratch.clear();
        self.scratch.push_str(&self.value[..bytes.start]);
        self.scratch.extend(chars());
        self.scratch.push_str(&self.value[bytes.end..]);
        self.finish_splice(
            Selection::at(r.start + added),
            self.scalars - r.len() + added,
            rev,
            note,
        )
    }
    fn finish_splice(
        &mut self,
        selection: Selection,
        scalars: usize,
        rev: u64,
        note: Note<'_, impl FnOnce(&str)>,
    ) -> Result<bool, &'static str> {
        if self.scratch == self.value {
            let old = std::mem::replace(&mut self.selection, selection);
            return Ok(selection != old);
        }
        self.sequence = if note.emit {
            note.field
                .history
                .as_ref()
                .unwrap()
                .record(0, &self.scratch, note.now)?
        } else {
            0
        };
        std::mem::swap(&mut self.scratch, &mut self.value);
        self.scalars = scalars;
        self.revision = rev;
        self.selection = selection;
        if note.emit {
            (note.send)(&self.value)
        }
        Ok(true)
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
        self.caret(key, field, |p| {
            if text.is_empty()
                || text
                    .chars()
                    .all(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n'))
            {
                return Ok(false);
            }
            p.splice(
                p.selection.range(),
                text,
                Note {
                    field,
                    now,
                    emit,
                    send,
                },
            )
        })
    }
    pub fn collapse(&self, key: Attachment, field: &Arc<Endpoint>, defer_reveal: bool) {
        self.update(key, field, |p| {
            let old = p.selection;
            p.selection = Selection::at(old.cursor);
            let was = std::mem::replace(&mut p.defer_reveal, defer_reveal);
            Ok(p.composing.clear() || p.selection != old || was != defer_reveal)
        })
        .expect("infallible selection");
    }
    pub fn pick(&self, key: Attachment, field: &Arc<Endpoint>, pick: Pick) -> bool {
        self.update(key, field, |p| {
            let old = p.selection;
            p.selection.pick(&p.value, p.scalars, pick);
            if old != p.selection {
                field.shelf.write().primary(p);
            }
            // Even a tap at the same scalar ends deferred touch reveal.
            let resumed = std::mem::take(&mut p.defer_reveal);
            Ok(p.composing.clear() || resumed || old != p.selection)
        })
        .expect("infallible selection")
    }
    pub(super) fn navigate(
        &self,
        key: Attachment,
        field: &Arc<Endpoint>,
        extend: bool,
        target: impl FnOnce(&str, u64, usize, &mut multiline::Predicted) -> Option<usize>,
    ) -> bool {
        self.caret(key, field, |p| {
            let old = p.selection;
            let Some(lines) = p.lines.as_mut() else {
                return Ok(false);
            };
            let Some(n) = target(&p.value, p.revision, old.cursor, lines) else {
                return Ok(false);
            };
            p.selection.move_to(n, extend);
            if old != p.selection {
                field.shelf.write().primary(p);
            }
            Ok(old != p.selection)
        })
        .expect("infallible movement")
    }
    pub fn command(
        &self,
        key: Attachment,
        cmd: Command,
        note: Note<'_, impl FnOnce(&str)>,
    ) -> Result<bool, &'static str> {
        let field = note.field;
        self.caret(key, field, |p| {
            p.command(cmd, &mut field.shelf.write(), note)
        })
    }
    // Touch focus on down must not shift the text underneath a pending tap.
    // The first actual caret operation (including a tap at the same scalar)
    // resumes reveal. A refused splice changes neither selection nor pose.
    fn caret(
        &self,
        key: Attachment,
        field: &Arc<Endpoint>,
        f: impl FnOnce(&mut Prediction) -> Result<bool, &'static str>,
    ) -> Result<bool, &'static str> {
        self.update(key, field, |p| {
            let changed = f(p)?;
            if changed {
                p.defer_reveal = false;
            }
            Ok(p.composing.clear() || changed)
        })
    }
    fn update(
        &self,
        key: Attachment,
        field: &Arc<Endpoint>,
        f: impl FnOnce(&mut Prediction) -> Result<bool, &'static str>,
    ) -> Result<bool, &'static str> {
        let mut p = field.state.lock().unwrap();
        if !f(&mut p)? {
            return Ok(false);
        }
        #[cfg(all(feature = "wayland", target_os = "linux"))]
        {
            p.paste_epoch = p.paste_epoch.saturating_add(1);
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
            if t.elements.accepts_input(key)
                && let Some(v) = t.elements.editors.get_mut(&key.0)
                && Arc::ptr_eq(&v.input, &field)
            {
                let (selection, mark) = p.composing.display(p.selection);
                let moved = v.selection != selection
                    || v.defer_reveal != p.defer_reveal
                    || v.marked != mark;
                t.layers.editor_lines_changed |= v.marked != mark;
                v.marked = mark;
                v.selection = selection;
                v.defer_reveal = p.defer_reveal;
                let edited = std::mem::take(&mut p.composing.dirty) || v.revision != p.revision;
                if edited {
                    v.revision = p.revision;
                    v.value.clear();
                    if mark.is_some() {
                        let r = selection::bytes(&p.value, p.selection.range());
                        v.value.push_str(&p.value[..r.start]);
                        v.value.push_str(&p.composing.text);
                        v.value.push_str(&p.value[r.end..]);
                    } else {
                        v.value.push_str(&p.value);
                    }
                }
                drop(p);
                if edited || moved {
                    t.layers.reveal_field(&t.elements, key.0);
                }
                if edited {
                    t.layers.text_changed(key.0, &t.elements);
                    changed = true;
                }
                if moved {
                    t.layers.invalidate_composition(
                        key.0,
                        t.elements.depth(key.0),
                        paint::Outputs::Draw,
                    );
                    changed = true;
                }
            }
        }
        if let Some(next) = focus.map(|a| a.filter(|k| t.elements.accepts_input(*k)))
            && t.elements.editor_focus != next
        {
            let old = std::mem::replace(&mut t.elements.editor_focus, next);
            for k in [old, next].into_iter().flatten().map(|k| k.0) {
                if t.elements.editors.contains_key(&k) {
                    t.layers.reveal_field(&t.elements, k);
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
    fn genuine_replacement_clamps_both_predicted_ends_but_an_echo_keeps_them() {
        let mut a = storage::Quota::detached_inline().allowance();
        let shelf = Shelf::new(&mut a).unwrap();
        let old = Mounted::prepare("Aé🙂 B", true, false, &shelf, &mut a).unwrap();
        let key = Attachment(Key::default(), 0);
        let i = Inbox::default();
        let now = Instant::now();
        assert!(i.append(key, &old.input, "!", now, true, |_| {}).unwrap());
        i.pick(key, &old.input, Pick::Caret(2, false));
        i.pick(key, &old.input, Pick::Caret(5, true));
        let mut echo = Mounted::prepare("Aé🙂 B!", false, false, &shelf, &mut a).unwrap();
        assert!(!echo.replaces(&old, now));
        let mut reset = Mounted::prepare("xyz", false, false, &shelf, &mut a).unwrap();
        assert!(reset.replaces(&old, now));
        assert_eq!(
            reset.selection,
            Selection {
                anchor: 2,
                cursor: 3
            }
        );
        assert!(
            i.append(key, &reset.input, "?", now, true, |s| assert_eq!(s, "xy?"))
                .unwrap()
        );
    }

    #[test]
    fn full_field_rejects_the_whole_commit_and_only_live_sent_prefixes_are_echoes() {
        let mut allowance = storage::Quota::detached_inline().allowance();
        let shelf = Shelf::new(&mut allowance).unwrap();
        let field =
            Mounted::prepare(&"a".repeat(LIMIT - 3), true, false, &shelf, &mut allowance).unwrap();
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

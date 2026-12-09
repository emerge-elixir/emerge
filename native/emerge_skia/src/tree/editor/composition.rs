//! A preedit overlays the committed selection only for layout. A `done` batch
//! computes its final splice and validates the next overlay before recording a
//! receipt, sending a callback or changing either value.
use super::*;

pub(crate) const MAX_CONTEXT: usize = 4000; // text-input-v3 byte limit
#[derive(Default)]
pub(crate) struct ImeBatch {
    pub delete: (u32, u32),
    pub commit: Option<String>,
    pub preedit: Option<String>,
    // Scalar offsets within preedit, None hides the caret.
    pub cursor: Option<(u32, u32)>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::tree) struct Marked {
    start: usize,
    removed: usize,
    added: usize,
    pub hidden: bool,
}
impl Marked {
    pub fn range(self) -> std::ops::Range<usize> {
        self.start..self.start + self.added
    }
    pub fn committed(self, i: usize) -> usize {
        if i <= self.start {
            i
        } else if i < self.start + self.added {
            self.start
        } else {
            i - self.added + self.removed
        }
    }
}
pub(super) struct Preedit {
    pub(super) text: String,
    cursor: Option<(u32, u32)>,
    len: usize,
    pub(super) dirty: bool,
}
impl Default for Preedit {
    fn default() -> Self {
        Self {
            text: String::with_capacity(MAX_CONTEXT),
            cursor: None,
            len: 0,
            dirty: false,
        }
    }
}
impl Preedit {
    pub(super) fn clear(&mut self) -> bool {
        let active = !self.text.is_empty();
        self.dirty |= active;
        self.text.clear();
        self.len = 0;
        active
    }
    pub(super) fn display(&self, s: Selection) -> (Selection, Option<Marked>) {
        if self.text.is_empty() {
            return (s, None);
        }
        let start = s.range().start;
        let (a, b) = self.cursor.unwrap_or((self.len as u32, self.len as u32));
        (
            Selection {
                cursor: start + b as usize,
                anchor: start + a as usize,
            },
            Some(Marked {
                start,
                added: self.len,
                removed: s.range().len(),
                hidden: self.cursor.is_none(),
            }),
        )
    }
}
pub(super) fn normalized(text: &str, multi: bool) -> impl Iterator<Item = char> + '_ {
    let mut cr = false;
    text.chars().filter_map(
        move |ch| match (multi, ch, std::mem::replace(&mut cr, ch == '\r')) {
            (true, '\r', _) => Some('\n'),
            (true, '\n', true) => None,
            (true, '\n', false) => Some('\n'),
            (_, '\r' | '\n' | '\t', _) => Some(' '),
            _ if ch.is_control() => None,
            _ => Some(ch),
        },
    )
}
impl Prediction {
    fn selected_bytes(&self) -> std::ops::Range<usize> {
        let r = self.selection.range();
        if r.start == self.scalars {
            self.value.len()..self.value.len()
        } else {
            selection::bytes(&self.value, r)
        }
    }
    fn ime(
        &mut self,
        b: &ImeBatch,
        note: Note<'_, impl FnOnce(&str)>,
    ) -> Result<bool, &'static str> {
        let selected = self.selection.range();
        let bytes = self.selected_bytes();
        let before = bytes
            .start
            .checked_sub(b.delete.0 as usize)
            .ok_or("invalid IME deletion")?;
        let after = bytes
            .end
            .checked_add(b.delete.1 as usize)
            .ok_or("invalid IME deletion")?;
        let left = self
            .value
            .get(before..bytes.start)
            .ok_or("invalid IME deletion")?
            .chars()
            .count();
        let right = self
            .value
            .get(bytes.end..after)
            .ok_or("invalid IME deletion")?
            .chars()
            .count();
        let insert = b
            .commit
            .as_deref()
            .filter(|s| normalized(s, note.field.multiline).next().is_some());
        let pre = b.preedit.as_deref().unwrap_or("");
        if pre.len() > MAX_CONTEXT || pre.contains('\0') {
            return Err("invalid IME preedit");
        }
        let plen = pre.chars().count();
        if b.cursor.is_some_and(|(a, b)| a.max(b) as usize > plen) {
            return Err("invalid IME cursor");
        }
        let chars = || normalized(insert.unwrap_or(""), note.field.multiline);
        let (add, n) = chars().fold((0, 0), |(a, n), c| (a + c.len_utf8(), n + 1));
        let retained = self.value.len() - (after - before);
        let keep = insert.is_none();
        let unselected = retained + add;
        let len = unselected + if keep { bytes.len() } else { 0 };
        if len > LIMIT || unselected + pre.len() > LIMIT {
            return Err("IME edit exceeds 65535 UTF-8 bytes");
        }
        let changed = if let Some(text) = insert
            && b.delete == (0, 0)
        {
            // Preserve tail-append receipt compression for ordinary IM commits.
            self.splice(selected, text, note)?
        } else if b.delete != (0, 0) {
            self.scratch.clear();
            self.scratch.push_str(&self.value[..before]);
            if keep {
                self.scratch.push_str(&self.value[bytes.clone()]);
            } else {
                self.scratch.extend(chars());
            }
            self.scratch.push_str(&self.value[after..]);
            let selection = if keep {
                Selection {
                    cursor: self.selection.cursor - left,
                    anchor: self.selection.anchor - left,
                }
            } else {
                Selection::at(selected.start - left + n)
            };
            let scalars = self.scalars - left - right + n - if keep { 0 } else { selected.len() };
            let rev = self
                .revision
                .checked_add(1)
                .ok_or("editor revision exhausted")?;
            self.finish_splice(selection, scalars, rev, note)?
        } else {
            false
        };
        let paint = self.composing.text != pre;
        let moved = !pre.is_empty() && self.composing.cursor != b.cursor;
        if paint {
            self.composing.text.clear();
            self.composing.text.push_str(pre);
            self.composing.dirty = true;
        }
        self.composing.len = plen;
        self.composing.cursor = b.cursor;
        if changed || paint || moved {
            self.defer_reveal = false;
        }
        Ok(changed || paint || moved)
    }
}
impl Inbox {
    pub(crate) fn ime(
        &self,
        key: Attachment,
        b: &ImeBatch,
        note: Note<'_, impl FnOnce(&str)>,
    ) -> Result<bool, &'static str> {
        self.update(key, note.field, |p| p.ime(b, note))
    }
    pub(crate) fn cancel_preedit(&self, key: Attachment, field: &Arc<Endpoint>) -> bool {
        self.update(key, field, |p| Ok(p.composing.clear()))
            .expect("infallible clear")
    }
}
#[cfg(all(feature = "wayland", target_os = "linux"))]
impl Endpoint {
    pub(crate) fn paste_epoch(&self) -> u64 {
        self.state.lock().unwrap().paste_epoch
    }
    pub(crate) fn stamp(&self) -> (u64, usize, usize, bool) {
        let p = self.state.lock().unwrap();
        (
            p.revision,
            p.selection.cursor,
            p.selection.anchor,
            !p.composing.text.is_empty(),
        )
    }
    pub(crate) fn surrounding<T>(&self, f: impl FnOnce(&str, usize, usize) -> T) -> T {
        let p = self.state.lock().unwrap();
        let r = p.selected_bytes();
        let marked = !p.composing.text.is_empty();
        let sel = if marked { 0 } else { r.len() };
        // Cannot advertise half a selection, nor put an embedded NUL on the wire.
        if sel > MAX_CONTEXT || (!marked && p.value[r.clone()].contains('\0')) {
            return f("", 0, 0);
        }
        let left = &p.value[..r.start];
        let right = &p.value[r.end..];
        let left = left.rsplit('\0').next().unwrap();
        let right = right.split('\0').next().unwrap();
        let spare = MAX_CONTEXT - sel;
        let take = left.len().min(spare - spare.div_ceil(2).min(right.len()));
        let left = &left[left.ceil_char_boundary(left.len() - take)..];
        let right = &right[..right.floor_char_boundary(right.len().min(spare - left.len()))];
        let a = left.len();
        let b = a + sel;
        let (cursor, anchor) = if p.selection.cursor < p.selection.anchor {
            (a, b)
        } else {
            (b, a)
        };
        if !marked || r.is_empty() {
            return f(&p.value[r.start - a..r.end + right.len()], cursor, anchor);
        }
        let mut text = arrayvec::ArrayString::<MAX_CONTEXT>::new();
        text.push_str(left);
        text.push_str(right);
        f(&text, a, a)
    }
}

#[cfg(all(test, feature = "wayland", target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn bounded_context_excludes_preedit_and_never_advertises_half_a_scalar_or_selection() {
        let mut a = storage::Quota::detached_inline().allowance();
        let shelf = Shelf::new(&mut a).unwrap();
        let value = "🙂".repeat(1800) + "à猫" + &"猫".repeat(1800);
        let field = Mounted::prepare(&value, true, false, &shelf, &mut a)
            .unwrap()
            .input;
        let key = Attachment(Key::default(), 0);
        let inbox = Inbox::default();
        inbox.pick(key, &field, Pick::Caret(1802, false));
        inbox.pick(key, &field, Pick::Caret(1800, true));
        field.surrounding(|s, c, a| {
            assert!(s.len() <= MAX_CONTEXT);
            assert_eq!(&s[c..a], "à猫");
            assert!(s.starts_with('🙂') && s.ends_with('猫'));
        });
        let apply = |pre: &str, del| {
            inbox.ime(
                key,
                &ImeBatch {
                    preedit: Some(pre.into()),
                    delete: del,
                    ..Default::default()
                },
                Note {
                    field: &field,
                    emit: false,
                    now: Instant::now(),
                    send: |_: &str| unreachable!(),
                },
            )
        };
        assert!(apply("x", (0, 0)).unwrap());
        field.surrounding(|s, c, a| {
            assert_eq!(c, a);
            assert_eq!(s[..c].chars().last(), Some('🙂'));
            assert!(s[c..].starts_with('猫'));
        });
        assert!(apply("new", (1, 0)).is_err());
        assert_eq!(field.state.lock().unwrap().composing.text, "x");
        inbox
            .command(
                key,
                Command::All,
                Note {
                    field: &field,
                    emit: false,
                    now: Instant::now(),
                    send: |_: &str| (),
                },
            )
            .unwrap();
        field.surrounding(|s, c, a| assert_eq!((s, c, a), ("", 0, 0)));
    }
}

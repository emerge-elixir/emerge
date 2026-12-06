use super::*;
use crate::{
    input::{MOD_ALT, MOD_CTRL, MOD_META, MOD_SHIFT},
    keys::CanonicalKey,
};
#[derive(Clone, Copy)]
pub(crate) enum Motion {
    Up,
    Down,
    Home,
    End,
}
impl Motion {
    pub fn key(key: CanonicalKey) -> Option<Self> {
        Some(match key {
            CanonicalKey::ArrowUp => Self::Up,
            CanonicalKey::ArrowDown => Self::Down,
            CanonicalKey::Home => Self::Home,
            CanonicalKey::End => Self::End,
            _ => return None,
        })
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Command {
    Left(bool),
    Right(bool),
    Home(bool),
    End(bool),
    Newline,
    All,
    Copy,
    Cut,
    Paste,
    Primary,
    Backspace,
    Delete,
}
impl Command {
    pub fn key(key: CanonicalKey, mods: u8) -> Option<Self> {
        use CanonicalKey as K;
        let shift = mods & MOD_SHIFT != 0;
        let shortcut = mods & (MOD_CTRL | MOD_META) != 0;
        let plain = mods & (MOD_CTRL | MOD_META | MOD_ALT) == 0;
        Some(match key {
            K::ArrowLeft if plain => Self::Left(shift),
            K::ArrowRight if plain => Self::Right(shift),
            K::Home if plain => Self::Home(shift),
            K::End if plain => Self::End(shift),
            K::A if shortcut => Self::All,
            K::C if shortcut => Self::Copy,
            K::X if shortcut => Self::Cut,
            K::V if shortcut => Self::Paste,
            K::Backspace => Self::Backspace,
            K::Delete => Self::Delete,
            _ => return None,
        })
    }
}
// Display-only contents. The writer reserves these buffers once, on the
// first accepted editor; it never reads or locks them.
#[derive(Clone)]
pub(in crate::tree) struct Shelf(Arc<Mutex<Clipboard>>);
impl Shelf {
    // Optional Wayland data device: one bounded incoming pipe, one advertised
    // immutable copy, up to two older copies being served, and replacement
    // overlap. One shelf per renderer, not one transfer bank per field.
    pub const CHARGE: usize = 2 * (LIMIT + 1)
        + 256
        + if cfg!(all(target_os = "linux", feature = "wayland")) {
            5 * (LIMIT + 1 + 4096)
        } else {
            0
        };
    pub fn new(funds: &mut storage::Allowance) -> Result<Self, String> {
        let grant = funds.reserve(Self::CHARGE)?;
        Ok(Self(Arc::new(Mutex::new(Clipboard {
            regular: String::with_capacity(LIMIT),
            primary: String::with_capacity(LIMIT),
            _grant: grant,
        }))))
    }
    pub(super) fn write(&self) -> std::sync::MutexGuard<'_, Clipboard> {
        self.0.lock().unwrap()
    }
}
pub(super) struct Clipboard {
    pub(super) regular: String,
    pub(super) primary: String,
    _grant: storage::Grant,
}
impl Clipboard {
    fn save(dest: &mut String, text: &str) {
        dest.clear();
        dest.push_str(text)
    }
    pub(super) fn primary(&mut self, p: &Prediction) {
        let r = p.selection.range();
        if !r.is_empty() {
            Self::save(&mut self.primary, &p.value[selection::bytes(&p.value, r)]);
        }
    }
}
#[cfg(all(target_os = "linux", feature = "wayland"))]
impl Endpoint {
    pub(crate) fn clipboard_copy(&self) -> Arc<str> {
        Arc::from(self.shelf.write().regular.as_str())
    }
}
impl Prediction {
    pub(super) fn command(
        &mut self,
        cmd: Command,
        clip: &mut Clipboard,
        note: Note<'_, impl FnOnce(&str)>,
    ) -> Result<bool, &'static str> {
        use Command::*;
        let old = self.selection;
        let r = old.range();
        let len = self.scalars;
        match cmd {
            Newline => return self.splice(r, "\n", note),
            Left(ext) => self.selection.move_to(
                if !ext && !r.is_empty() {
                    r.start
                } else {
                    old.cursor.saturating_sub(1)
                },
                ext,
            ),
            Right(ext) => self.selection.move_to(
                if !ext && !r.is_empty() {
                    r.end
                } else {
                    (old.cursor + 1).min(len)
                },
                ext,
            ),
            Home(ext) => self.selection.move_to(0, ext),
            End(ext) => self.selection.move_to(len, ext),
            All => {
                self.selection = Selection {
                    anchor: 0,
                    cursor: len,
                }
            }
            Copy | Cut => {
                if r.is_empty() {
                    return Ok(false);
                }
                let selected = selection::bytes(&self.value, r.clone());
                if matches!(cmd, Cut) {
                    if !self.splice(r, "", note)? {
                        return Ok(false);
                    }
                    // The previous value is in scratch after a successful swap.
                    Clipboard::save(&mut clip.regular, &self.scratch[selected]);
                    Clipboard::save(&mut clip.primary, &clip.regular);
                    return Ok(true);
                }
                Clipboard::save(&mut clip.regular, &self.value[selected]);
                clip.primary(self);
                return Ok(false);
            }
            Paste | Primary => {
                let s = if matches!(cmd, Primary) {
                    &clip.primary
                } else {
                    &clip.regular
                };
                return if s.is_empty() {
                    Ok(false)
                } else {
                    self.splice(r, s, note)
                };
            }
            Backspace | Delete => {
                let r = if !r.is_empty() {
                    r
                } else if matches!(cmd, Delete) {
                    r.start..(r.start + 1).min(len)
                } else {
                    r.start.saturating_sub(1)..r.start
                };
                return self.splice(r, "", note);
            }
        }
        if self.selection != old {
            clip.primary(self);
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

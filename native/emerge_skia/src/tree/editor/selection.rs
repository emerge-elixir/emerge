//! Cursor and anchor in Unicode scalar indices. Only UTF-8 transport and
//! String splices use byte offsets. Word picks use UAX #29 (including spaces).
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::tree) struct Selection {
    pub cursor: usize,
    pub anchor: usize,
}
impl Selection {
    pub fn at(index: usize) -> Self {
        Self {
            cursor: index,
            anchor: index,
        }
    }
    pub fn range(self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }
    pub fn move_to(&mut self, n: usize, extend: bool) {
        self.cursor = n;
        if !extend {
            self.anchor = n;
        }
    }
    pub fn pick(&mut self, text: &str, len: usize, pick: Pick) {
        match pick {
            Pick::Word(c) => {
                let c = c.min(len.saturating_sub(1));
                let range = text
                    .split_word_bounds()
                    .scan(0, |start, word| {
                        let a = *start;
                        *start += word.chars().count();
                        Some(a..*start)
                    })
                    .find(|r| r.contains(&c))
                    .unwrap_or(0..0);
                *self = Self {
                    anchor: range.start,
                    cursor: range.end,
                };
            }
            Pick::Caret(i, extend) => self.move_to(i.min(len), extend),
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) enum Pick {
    Word(usize),
    Caret(usize, bool),
}
pub(super) fn bytes(text: &str, r: Range<usize>) -> Range<usize> {
    let mut chars = text.char_indices();
    let start = chars.nth(r.start).map_or(text.len(), |p| p.0);
    let end = if r.is_empty() {
        start
    } else {
        chars.nth(r.len() - 1).map_or(text.len(), |p| p.0)
    };
    start..end
}

//! Presence bits only. Application messages stay in the installed BEAM route.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Actions(u16);
impl Actions {
    pub const CLICK: u16 = 1;
    pub const FOCUS: u16 = 2;
    pub const BLUR: u16 = 4;
    pub const PRESS: u16 = 8;
    pub const UP: u16 = 16;
    pub const DOWN: u16 = 32;
    pub const LEFT: u16 = 64;
    pub const RIGHT: u16 = 128;
    const DRAG: u16 = 256;
    pub const EDITOR: u16 = 512;
    pub const SLIDER: u16 = 4096;
    pub(super) fn slider(&mut self) {
        self.0 |= Self::SLIDER;
    }
    pub const KEYS: u16 = 2048;
    pub const CHANGE: u16 = 1024;
    pub(super) fn editor(&mut self) {
        self.0 |= Self::EDITOR;
    }
    pub(super) fn set(&mut self, tag: u8, enabled: bool) {
        let bit = match tag {
            40 => Self::CLICK,
            56 => Self::CHANGE,
            57 => Self::FOCUS,
            58 => Self::BLUR,
            61 => Self::PRESS,
            68..=70 => Self::KEYS,
            71 => Self::UP,
            72 => Self::DOWN,
            73 => Self::LEFT,
            74 => Self::RIGHT,
            88 => Self::DRAG,
            _ => unreachable!(),
        };
        if enabled {
            self.0 |= bit
        } else {
            self.0 &= !bit
        }
    }
    pub fn has(self, mask: u16) -> bool {
        self.0 & mask != 0
    }
    pub fn focusable(self) -> bool {
        self.has(Self::FOCUS | Self::BLUR | Self::PRESS | Self::EDITOR | Self::SLIDER | Self::KEYS)
    }
    pub fn any(self) -> bool {
        self.0 != 0
    }
    pub fn drag(self) -> bool {
        self.has(Self::DRAG)
    }
    pub fn swipes(self) -> bool {
        self.has(Self::UP | Self::DOWN | Self::LEFT | Self::RIGHT)
    }
    pub fn has_competitor(self) -> bool {
        self.has(Self::CLICK | Self::PRESS) || self.swipes()
    }
}

/// Folded over disjoint children of a validated order (at most 1M live
/// nodes plus a 1M-record edit before admission). Keep the descendant sum
/// across attrs-only edits: toggling the owner's bit never reopens an order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FocusStops(u32);
impl FocusStops {
    const OWN: u32 = 1 << 31;
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn children(self) -> u32 {
        self.0 & !Self::OWN
    }
    pub fn total(self) -> u32 {
        self.children() + u32::from(self.0 & Self::OWN != 0)
    }
    pub fn add_child(&mut self, child: Self) {
        self.0 += child.total();
    }
    pub fn set_own(&mut self, own: bool) {
        self.0 = self.children() | if own { Self::OWN } else { 0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_focus_order_and_owner_only_edits_fit_one_word() {
        assert_eq!(size_of::<FocusStops>(), 4);
        let mut stop = FocusStops::default();
        stop.set_own(true);
        let mut root = FocusStops::default();
        for _ in 1..1_000_000 {
            root.add_child(stop);
        }
        for own in [true, false, false, true] {
            root.set_own(own);
            assert_eq!(root.children(), 999_999);
            assert_eq!(root.total(), 999_999 + u32::from(own));
        }
    }
}

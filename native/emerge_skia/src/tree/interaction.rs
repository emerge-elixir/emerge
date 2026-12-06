//! Presence bits only. Application messages stay in the installed BEAM route.
pub(crate) mod styles;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Actions([u8; 3]);
impl Actions {
    // Three bytes leave room for the escape discriminator in a 40-byte HitSite.
    fn bits(self) -> u32 {
        let [a, b, c] = self.0;
        u32::from_le_bytes([a, b, c, 0])
    }
    fn update(&mut self, mask: u32, enabled: bool) {
        let bits = if enabled {
            self.bits() | mask
        } else {
            self.bits() & !mask
        };
        let [a, b, c, _] = bits.to_le_bytes();
        self.0 = [a, b, c];
    }
    pub const VIRTUAL: u32 = 1 << 21;
    pub const MOUSE_DOWN: u32 = 1 << 13;
    pub const MOUSE_UP: u32 = 1 << 14;
    pub const MOUSE_ENTER: u32 = 1 << 15;
    pub const MOUSE_LEAVE: u32 = 1 << 16;
    pub const MOUSE_MOVE: u32 = 1 << 17;
    pub const STYLE_OVER: u32 = 1 << 18;
    pub const STYLE_DOWN: u32 = 1 << 19;
    pub const STYLE_FOCUS: u32 = 1 << 20;
    pub const STYLE: u32 = Self::STYLE_OVER | Self::STYLE_DOWN | Self::STYLE_FOCUS;
    pub const HOVER_PATH: u32 = Self::HOVER | Self::STYLE_OVER;
    pub(super) fn styles(&mut self, mask: u8) {
        self.update(Self::STYLE_OVER, mask & 1 != 0);
        self.update(Self::STYLE_FOCUS, mask & 2 != 0 && self.focusable());
        self.update(Self::STYLE_DOWN, mask & 4 != 0);
    }
    pub const HOVER: u32 = Self::MOUSE_ENTER | Self::MOUSE_LEAVE;
    pub const MOUSE: u32 = Self::MOUSE_DOWN | Self::MOUSE_UP | Self::HOVER | Self::MOUSE_MOVE;
    // Down also competes with the existing focus/gesture/control press owners;
    // move competes with all ordinary cursor owners. Up is location-only.
    pub const PRIMARY_PRESS: u32 = !(Self::MOUSE | Self::STYLE) | Self::MOUSE_DOWN;
    pub const CLICK: u32 = 1;
    pub const FOCUS: u32 = 2;
    pub const BLUR: u32 = 4;
    pub const PRESS: u32 = 8;
    pub const UP: u32 = 16;
    pub const DOWN: u32 = 32;
    pub const LEFT: u32 = 64;
    pub const RIGHT: u32 = 128;
    const DRAG: u32 = 256;
    pub const EDITOR: u32 = 512;
    pub const SLIDER: u32 = 4096;
    pub(super) fn slider(&mut self) {
        self.update(Self::SLIDER, true);
    }
    pub const KEYS: u32 = 2048;
    pub const CHANGE: u32 = 1024;
    pub(super) fn editor(&mut self) {
        self.update(Self::EDITOR, true);
    }
    pub(super) fn set(&mut self, tag: u8, enabled: bool) {
        let bit = match tag {
            40 => Self::CLICK,
            41 => Self::MOUSE_DOWN,
            42 => Self::MOUSE_UP,
            43 => Self::MOUSE_ENTER,
            44 => Self::MOUSE_LEAVE,
            45 => Self::MOUSE_MOVE,
            56 => Self::CHANGE,
            57 => Self::FOCUS,
            58 => Self::BLUR,
            61 => Self::PRESS,
            68..=70 => Self::KEYS,
            71 => Self::UP,
            72 => Self::DOWN,
            73 => Self::LEFT,
            74 => Self::RIGHT,
            75 => Self::VIRTUAL,
            88 => Self::DRAG,
            _ => unreachable!(),
        };
        self.update(bit, enabled);
    }
    pub fn has(self, mask: u32) -> bool {
        self.bits() & mask != 0
    }
    pub fn focusable(self) -> bool {
        self.has(Self::FOCUS | Self::BLUR | Self::PRESS | Self::EDITOR | Self::SLIDER | Self::KEYS)
    }
    pub(super) fn mouse_bits(self) -> u8 {
        ((self.bits() & (Self::MOUSE | Self::STYLE)) >> 13) as u8
    }
    pub(super) fn mouse_mask(bits: u8) -> u32 {
        u32::from(bits) << 13
    }
    pub fn any(self) -> bool {
        self.bits() != 0
    }
    pub fn same_behavior(self, other: Self) -> bool {
        (self.bits() ^ other.bits()) & !Self::STYLE == 0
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

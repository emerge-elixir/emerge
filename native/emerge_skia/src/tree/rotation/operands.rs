//! Declaration proof, not another measurement. Negative facts union over
//! ordinary children, so a sparse descendant edit rechecks its consumers.
use super::*;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) struct Operands(u8);
impl Operands {
    const OFFER: u8 = 1;
    const WIDTH: u8 = 2;
    const HEIGHT: u8 = 4;
    const INLINE: u8 = 8;
    const WRAP: u8 = 16;
    const WIDTH_AT_HEIGHT: u8 = 32;
    pub(super) fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
    pub(super) fn width_sensitive(self) -> bool {
        self.0 & Self::OFFER != 0
    }
    pub(super) fn measures(self) -> bool {
        self.0 & Self::WIDTH == 0
    }
    pub(super) fn measures_at_height(self) -> bool {
        self.0 & Self::WIDTH_AT_HEIGHT == 0
    }
    pub(super) fn fits(self) -> bool {
        self.0 & Self::HEIGHT == 0
    }
    pub(super) fn wrap_slot(self) -> bool {
        self.0 & Self::WRAP == 0
    }
    pub(super) fn edge(shape: Shape, a: &Attrs, tree: &Subtree, sensitive: bool) -> Self {
        let b = a.sizing;
        let kids = tree.children.operands;
        let plain = a.layout_scale.is_none()
            && a.rotation == Rotation::default()
            && !a.animation.sampled()
            && !a.states.any()
            && !a.scroll.port()
            && !a.wide_label_metrics()
            && a.decor.border == [0.; 4]
            && b.padding
                .into_iter()
                .chain(b.spacing)
                .all(|n| n.abs() <= scale::LABEL_METRIC_LIMIT);
        let natural = |l| matches!(l, Length::Auto | Length::Content);
        let pixel = |l| matches!(l,Length::Px(v) if v <= wire::CHANGE_WIDTH_LIMIT);
        let text = shape == Shape::Text
            && natural(b.width)
            && natural(b.height)
            && b.padding == [0.; 4]
            && !a.multiline;
        let independent = plain && !tree.mounted_enter && !a.animation.has_exit();
        let group = matches!(shape, Shape::El | Shape::Column | Shape::Row);
        let cross = matches!(shape, Shape::Row | Shape::El) && kids.measures_at_height();
        let body = (natural(b.height) || pixel(b.height))
            && tree.mounts == 0
            && (shape == Shape::Empty || group && kids.measures() || pixel(b.height) && cross);
        let width = independent
            && (text
                || shape == Shape::Image && natural(b.width) && pixel(b.height)
                || body && (natural(b.width) || pixel(b.width)));
        let at_height = width
            || independent
                && tree.mounts == 0
                && b.height == Length::Fill
                && (shape == Shape::Image && natural(b.width)
                    || cross && (pixel(b.width) || natural(b.width)));
        // A nested Row may need to divide width before its paragraph can
        // reflow. None of the accepted child heights reads the reveal height.
        let fitted = (group || shape == Shape::WrappedRow)
            && tree.mounts == 0
            && kids.fits()
            && (natural(b.height) || pixel(b.height))
            && (natural(b.width) || b.width == Length::Fill || pixel(b.width));
        let paragraph = shape == Shape::Paragraph
            && b.width == Length::Fill
            && natural(b.height)
            && tree.direct == 1
            && kids.0 & Self::INLINE == 0;
        let height = plain
            && (paragraph
                || shape == Shape::Empty && natural(b.height) && b.padding == [0.; 4]
                || independent
                    && (text
                        || fitted
                        || shape == Shape::Image
                            && natural(b.height)
                            && (b.width == Length::Fill || pixel(b.width))));
        let inline = plain && text && a.float_side().is_none();
        // Image metrics do not feed a direct wrap slot (the original image
        // family deliberately did not constrain its unused font or spacing).
        let wrap_image = shape == Shape::Image
            && !tree.mounted_enter
            && !a.animation.has_exit()
            && !a.animation.sampled()
            && !a.states.any()
            && !a.scroll.port()
            && a.layout_scale.is_none()
            && a.rotation == Rotation::default()
            && a.declared_axes == [DeclaredAxis::Content, DeclaredAxis::Pixel]
            && pixel(b.height)
            && a.decor.border == [0.; 4]
            && b.padding.iter().all(|&v| v <= wire::ENTER_OFFSET_LIMIT);
        let wrap = tree.mounts == 0
            && (wrap_image || width || independent && body && b.width.independent_fill());
        Self(
            u8::from(sensitive)
                | (u8::from(!width) * Self::WIDTH)
                | (u8::from(!height) * Self::HEIGHT)
                | (u8::from(!inline) * Self::INLINE)
                | (u8::from(!wrap) * Self::WRAP)
                | (u8::from(!at_height) * Self::WIDTH_AT_HEIGHT),
        )
    }
}

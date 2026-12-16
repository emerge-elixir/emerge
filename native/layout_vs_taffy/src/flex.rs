use crate::scene::{BoxStyle, Kind, Scene, Width};
use emerge_skia::tree::Rect as Frame;
use std::time::{Duration, Instant};
use taffy::prelude::*;

fn style(b: BoxStyle, parent: Option<Kind>) -> Style {
    let mut style = Style {
        display: Display::Flex,
        flex_direction: if b.kind == Kind::Column {
            FlexDirection::Column
        } else {
            FlexDirection::Row
        },
        flex_wrap: if b.kind == Kind::Wrap {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        },
        align_items: AlignItems::START,
        flex_shrink: 0.,
        padding: Rect::length(f32::from(b.padding)),
        gap: Size {
            width: length(b.gap),
            height: length(b.gap),
        },
        ..Style::default()
    };
    if let Some(h) = b.height {
        style.size.height = length(h);
    }
    match b.width {
        Width::Px(w) => style.size.width = length(w),
        Width::Content => (),
        Width::Fill => match parent {
            None => style.size.width = percent(1.),
            Some(Kind::Column) => style.align_self = Some(AlignSelf::STRETCH),
            _ => {
                style.min_size.width = length(0.);
                style.flex_basis = length(0.);
                style.flex_grow = 1.;
            }
        },
    }
    style
}

pub struct Frames {
    pub absolute: Vec<Frame>,
    pub relative: Vec<Frame>,
}

pub struct Flex {
    tree: TaffyTree,
    ids: Vec<NodeId>,
}

impl Flex {
    pub fn new(Scene(nodes): &Scene) -> Self {
        let mut tree = TaffyTree::new();
        tree.disable_rounding();
        let mut parents = vec![None; nodes.len()];
        for n in nodes {
            for &c in &n.children {
                parents[c] = Some(n.style.kind);
            }
        }
        let mut ids = Vec::with_capacity(nodes.len());
        for (n, parent) in nodes.iter().zip(parents) {
            let children: Vec<_> = n.children.iter().map(|&c| ids[c]).collect();
            ids.push(
                tree.new_with_children(style(n.style, parent), &children)
                    .unwrap(),
            );
        }
        Self { tree, ids }
    }

    pub fn resize_leaf(&mut self, height: u16) {
        let leaf = self.ids[0];
        let mut style = self.tree.style(leaf).unwrap().clone();
        style.size.height = length(height);
        self.tree.set_style(leaf, style).unwrap();
    }

    pub fn layout(&mut self, width: f32, height: f32) -> Duration {
        let root = *self.ids.last().unwrap();
        let space = Size {
            width: length(width),
            height: length(height),
        };
        let start = Instant::now();
        self.tree.compute_layout(root, space).unwrap();
        start.elapsed()
    }

    // Taffy stores parent-relative offsets. Only convert for untimed validation.
    pub fn frames(&self, Scene(nodes): &Scene) -> Frames {
        let relative: Vec<_> = self
            .ids
            .iter()
            .map(|&id| {
                let l = self.tree.layout(id).unwrap();
                Frame {
                    x: l.location.x,
                    y: l.location.y,
                    width: l.size.width,
                    height: l.size.height,
                }
            })
            .collect();
        let mut absolute = relative.clone();
        for (i, n) in nodes.iter().enumerate().rev() {
            for &c in &n.children {
                absolute[c].x += absolute[i].x;
                absolute[c].y += absolute[i].y;
            }
        }
        Frames { absolute, relative }
    }
}

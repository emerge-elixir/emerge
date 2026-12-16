use Kind::*;
use Width::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Row = 1,
    Wrap = 2,
    Column = 3,
    Leaf = 4,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Width {
    Fill,
    Content,
    Px(u16),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct BoxStyle {
    pub kind: Kind,
    pub width: Width,
    pub height: Option<u16>,
    pub padding: u16,
    pub gap: u16,
}

// Postorder: children precede parents and the first leaf is always index zero.
pub struct Node {
    pub style: BoxStyle,
    pub children: Vec<usize>,
}

#[derive(Default)]
pub struct Scene(pub Vec<Node>);

impl Scene {
    fn add(&mut self, style: BoxStyle, children: Vec<usize>) -> usize {
        self.0.push(Node { style, children });
        self.0.len() - 1
    }

    fn leaf(&mut self, width: Width, height: u16) -> usize {
        self.add(
            BoxStyle {
                kind: Leaf,
                width,
                height: Some(height),
                padding: 0,
                gap: 0,
            },
            vec![],
        )
    }

    fn group(
        &mut self,
        kind: Kind,
        width: Width,
        padding: u16,
        gap: u16,
        children: Vec<usize>,
    ) -> usize {
        self.add(
            BoxStyle {
                kind,
                width,
                height: None,
                padding,
                gap,
            },
            children,
        )
    }

    // Same topology, alternating axes, padding and leaf sizes as Taffy's relayout.rs.
    pub fn nested(fanout: usize, depth: usize) -> Self {
        fn build(s: &mut Scene, fanout: usize, level: usize, depth: usize) -> usize {
            if level == depth {
                return s.leaf(Px(10), 10);
            }
            let children = (0..fanout)
                .map(|_| build(s, fanout, level + 1, depth))
                .collect();
            let kind = if level.is_multiple_of(2) { Column } else { Row };
            s.group(
                kind,
                if level == 0 { Fill } else { Content },
                1,
                0,
                children,
            )
        }
        let mut scene = Self::default();
        build(&mut scene, fanout, 0, depth);
        scene
    }

    pub fn feed(count: usize) -> Self {
        let mut s = Self::default();
        let rows = (0..count)
            .map(|i| {
                let avatar = s.leaf(Px(32), 32);
                let title = s.leaf(Fill, 18);
                let detail = s.leaf(Px(128 + (i % 80) as u16), 14);
                let body = s.group(Column, Fill, 0, 4, vec![title, detail]);
                let badge = s.leaf(Px(64), 20);
                s.group(Row, Fill, 8, 12, vec![avatar, body, badge])
            })
            .collect();
        s.group(Column, Fill, 12, 4, rows);
        s
    }

    pub fn chips(count: usize) -> Self {
        let mut s = Self::default();
        let chips = (0..count)
            .map(|i| s.leaf(Px(60 + (i % 7) as u16 * 12), 24))
            .collect();
        s.group(Wrap, Fill, 8, 6, chips);
        s
    }
}

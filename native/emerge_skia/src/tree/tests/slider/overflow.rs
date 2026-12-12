//! The slider and rounded wrapper are not clips. The stationary port is.
use super::*;
use crate::tree::interaction::styles;

fn spread(size: f64, rgba: [u8; 4]) -> Bytes {
    [52, 1]
        .into_iter()
        .chain([0., 0., 0., size].into_iter().flat_map(f64::to_be_bytes))
        .chain([1])
        .chain(rgba)
        .chain([0])
        .collect()
}
const GOLD: [u8; 4] = [255, 220, 120, 255];
const CYAN: [u8; 4] = [0, 220, 255, 255];
const BASE: [u8; 4] = [50, 50, 50, 255];
const FILL: [u8; 4] = [0, 180, 0, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
fn fixture(svg: bool) -> Tree {
    let size = |tag, n: f64| [vec![tag, 0], n.to_be_bytes().to_vec()].concat();
    let thumb = if svg {
        node(
            9,
            9,
            block(&[
                px(1, 20.),
                px(2, 20.),
                images::path("test_assets/single_axis_square.svg"),
                vec![64, 1],
            ]),
            &[],
        )
    } else {
        node(
            9,
            4,
            block(&[
                px(1, 20.),
                px(2, 20.),
                size(13, 10.),
                color([255; 3]),
                spread(10., GOLD),
            ]),
            &[],
        )
    };
    let rail = |id, rgba: [u8; 4]| {
        node(
            id,
            4,
            block(&[px(2, 8.), color([rgba[0], rgba[1], rgba[2]])]),
            &[],
        )
    };
    let wire = upload(&[
        node(1, 4, block(&[size(3, 20.)]), &[2]),
        node(2, 4, block(&[px(1, 180.), px(2, 90.), vec![7, 1]]), &[3]),
        node(3, 3, block(&[size(3, 24.)]), &[4, 10]),
        node(4, 4, block(&[size(13, 12.)]), &[5]),
        node(5, 4, block(&[]), &[6]),
        node(
            6,
            13,
            block(&[
                number(80, 0.),
                number(81, 100.),
                number(82, if svg { 50. } else { 100. }),
                number(83, 1.),
                px(1, 120.),
                px(2, 30.),
                state(59, &[spread(12., CYAN)]),
            ]),
            &[7, 8, 9],
        ),
        rail(7, BASE),
        rail(8, FILL),
        thumb,
        node(10, 4, block(&[px(2, 100.)]), &[]),
    ]);
    let mut t = Tree::for_session(0);
    Publisher::new(0).apply(&wire, 1.).unwrap().install(&mut t);
    t
}
fn draw(t: &mut Tree) -> paint::Scene {
    t.refresh(220., 130., 1.).unwrap();
    t.seal().unwrap()
}
fn scroll(t: &mut Tree, dy: u32) {
    let range = t.layers.scroll.view(t.elements.ids[&2]).range[1];
    assert!(range >= dy as f32);
    assert!(scrolling::set_input(
        t,
        2,
        [0., f64::from(dy) / f64::from(range)],
        dy.into(),
        None
    ));
}
fn pixel(data: &[u8], x: usize, y: usize) -> [u8; 4] {
    data.as_chunks::<4>().0[y * 220 + x]
}
#[test]
fn thumb_and_focus_glows_escape_the_rounded_slot_but_stop_at_the_port() {
    let mut t = fixture(false);
    let first = draw(&mut t);
    let off = first.rasterize().unwrap();
    // Host (44,44)..(164,74); thumb center (154,59), radius 10 + spread 10.
    assert_eq!(pixel(&off, 154, 41), GOLD);
    assert_eq!(pixel(&off, 169, 59), GOLD);
    assert_eq!(pixel(&off, 80, 41), [0; 4]);
    let key = first
        .navigation
        .as_ref()
        .unwrap()
        .tab(None, false)
        .unwrap()
        .key;
    let styles = styles::Inbox::default();
    assert!(styles.post(&styles::Selection {
        focus: Some(key),
        ..Default::default()
    }));
    assert!(styles.collect(&mut t, false));
    for dy in [0, 12, 24] {
        if dy != 0 {
            scroll(&mut t, dy);
        }
        let s = draw(&mut t);
        let pixels = s.rasterize().unwrap();
        assert!(pixels == draw(&mut t).rasterize().unwrap());
        let y = 59 - dy as usize;
        assert_eq!(pixel(&pixels, 169, y), GOLD);
        assert_eq!(pixel(&pixels, 154, y), [255; 4]);
        for (x, ink) in [(154, GOLD), (80, CYAN)] {
            assert_eq!(
                pixel(&pixels, x, y - 18),
                if y - 18 < 20 { [0; 4] } else { ink }
            );
        }
        assert_eq!(pixel(&pixels, 41, y), CYAN);
        assert_eq!(pixel(&pixels, 175, y), CYAN);
        assert!(
            s.hits
                .listener_at(s.viewport, 169., y as f32)
                .is_none_or(|h| h.key != key)
        );
        let hit = s.hits.listener_at(s.viewport, 154., y as f32).unwrap();
        assert_eq!((hit.key, hit.local), (key, [110., 15.]));
    }
    assert!(first.rasterize().unwrap() == off);
}
#[test]
fn resolving_a_scrolled_svg_thumb_covers_both_rails_without_repainting_pinned_frames() {
    let mut t = fixture(true);
    let (ticket, request) = t.next_image().unwrap();
    let first = draw(&mut t);
    scroll(&mut t, 12);
    let pending = draw(&mut t);
    let check = |s: &paint::Scene, y, ready| {
        let pixels = s.rasterize().unwrap();
        for (x, rail) in [(98, FILL), (110, BASE)] {
            assert_eq!(pixel(&pixels, x, y), if ready { RED } else { rail });
        }
        assert_eq!(pixel(&pixels, 90, y), FILL);
        assert_eq!(pixel(&pixels, 118, y), BASE);
    };
    check(&pending, 47, false);
    assert!(images::loader().fulfill(request, |source| t.complete_image(&ticket, source)));
    let loaded = draw(&mut t);
    check(&loaded, 47, true);
    check(&draw(&mut t), 47, true);
    scroll(&mut t, 24);
    check(&draw(&mut t), 35, true);
    check(&first, 59, false);
    check(&pending, 47, false);
    check(&loaded, 47, true);
}

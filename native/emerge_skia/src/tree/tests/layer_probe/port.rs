use super::visible::{cards, scroll_cards};
use super::*;
use scrolling::recordings::move_to;
pub(in crate::tree::tests) mod measurements;

#[cfg(target_pointer_width = "64")]
#[test]
fn coverage_uses_the_existing_local_slot() {
    assert!(size_of::<paint::Local>() <= 224);
}

fn attrs(bg: Option<[u8; 3]>) -> Bytes {
    block(
        &[px(1, 340.), px(2, 200.), vec![7, 1]]
            .into_iter()
            .chain(bg.map(color))
            .collect::<Vec<_>>(),
    )
}
const BG: [u8; 3] = [19, 33, 50];
fn listing(background: Option<[u8; 3]>, rich: bool) -> Tree {
    let mut t = Tree::for_session(0);
    let ids = (10..330).step_by(2).collect::<Vec<_>>();
    let wire = upload(
        &std::iter::once(node(1, 3, attrs(background), &ids))
            .chain(ids.iter().flat_map(|&id| {
                let fields = [px(1, 340.), px(2, 20.), vec![40, 1]];
                let label = if rich {
                    format!("Line {id} - abc def ghi jkl")
                } else {
                    "x".to_owned()
                };
                [
                    node(id, 4, block(&fields), &[id + 1]),
                    node(id + 1, 5, text(&label), &[]),
                ]
            }))
            .collect::<Vec<_>>(),
    );
    t.upload(&wire).unwrap();
    t
}
fn frame(t: &mut Tree, dy: f64, serial: u64) -> Scene {
    if serial != 0 {
        move_to(t, 1, dy, serial);
    }
    t.layout(340., 200., 1.).unwrap();
    assert!(t.collect_if_available());
    t.seal().unwrap()
}
fn compare(cache: &mut PortCache, s: &Scene) {
    let direct = s.rasterize().unwrap();
    let pixels = cache.raster(s).unwrap();
    if let Some(i) = pixels.iter().zip(&direct).position(|(a, b)| a != b) {
        panic!(
            "first difference at ({},{}): {} vs {}",
            i / 4 % 340,
            i / 4 / 340,
            pixels[i],
            direct[i]
        );
    }
}
// Use a strict subset of the PRIME test target. First move far enough to
// request renewal, reverse, then edit inside the original snapshot. Each
// later six-frame block starts with a visible change and pans one pixel.
pub(crate) fn port_edits() -> impl Iterator<Item = Scene> {
    let mut t = listing(Some(BG), true);
    let mut ids = (10..330).step_by(2).collect::<Vec<_>>();
    (0..48).map(move |i| {
        let edit = match i {
            6 => Some(set(15, 5, text("Changed text: uppercase WIDE"))),
            12 => Some(set(
                14,
                4,
                block(&[px(1, 340.), px(2, 20.), number(16, 13.)]),
            )),
            18 => {
                ids.insert(3, 400);
                Some(patch(
                    1,
                    1,
                    &[
                        edges(1, 3, &ids),
                        node(400, 4, block(&[px(1, 340.), px(2, 20.)]), &[401]),
                        node(401, 5, text("newly inserted row"), &[]),
                    ],
                ))
            }
            24 => {
                ids.remove(3);
                Some(patch(400, 0, &[]))
            }
            30 => {
                ids.swap(4, 6);
                Some(order(1, 3, &ids))
            }
            36 => Some(set(1, 3, attrs(Some([90, 50, 20])))),
            _ => None,
        };
        if let Some(edit) = edit {
            t.patch(&edit).unwrap();
        }
        if i != 0 {
            let offset = match i {
                2 => 21.,
                3 | 5 => 61.,
                4 => 101.,
                _ => (i % 2 + 1) as f64,
            };
            move_to(&mut t, 1, offset, i);
        }
        t.layout(584., 506., if i < 42 { 1. } else { 1.25 })
            .unwrap();
        assert!(t.collect_if_available());
        t.seal().unwrap()
    })
}

#[test]
fn visible_edits_inherited_size_topology_and_scale_break_reuse() {
    let mut c = PortCache::default();
    for (i, scene) in port_edits().enumerate() {
        let hits = c.stats().hits;
        assert!(
            c.raster(&scene).unwrap() == scene.rasterize().unwrap(),
            "frame {i}"
        );
        if i % 6 == 0 {
            assert_eq!(hits, c.stats().hits, "changed frame {i}");
        } else if i % 6 >= 3 && i < 42 {
            assert_eq!(hits + 1, c.stats().hits, "warm frame {i}");
        }
    }
}

#[test]
fn scroll_versions_and_background_belong_to_installed_readers() {
    let mut t = listing(Some(BG), true);
    let mut c = PortCache::default();
    compare(&mut c, &frame(&mut t, 0., 0));
    assert_eq!(c.stats().stores, 0);
    compare(&mut c, &frame(&mut t, 1., 1));
    let allocation = c.snapshot_address();
    let pinned = frame(&mut t, 2., 2);
    compare(&mut c, &pinned);
    assert_eq!((c.stats().stores, c.stats().hits), (1, 1));
    let hit = pinned.hits.target_at(pinned.viewport, 20., 45.).unwrap();
    compare(&mut c, &pinned);
    assert_eq!(c.stats().hits, 1);
    t.patch(&set(15, 5, text("A different nested label")))
        .unwrap();
    let edited = frame(&mut t, 3., 3);
    compare(&mut c, &edited);
    assert_eq!((c.stats().stores, c.stats().hits), (1, 1));
    drop(edited);
    compare(&mut c, &frame(&mut t, 4., 4));
    compare(&mut c, &frame(&mut t, 5., 5));
    assert_eq!((c.stats().stores, c.stats().hits), (2, 2));
    compare(&mut c, &pinned);
    assert_eq!(
        pinned.hits.target_at(pinned.viewport, 20., 45.).unwrap(),
        hit
    );
    assert_eq!(c.stats().hits, 2);
    t.patch(&set(1, 3, attrs(Some([42, 121, 160])))).unwrap();
    compare(&mut c, &frame(&mut t, 6., 6));
    assert_eq!(c.stats().hits, 2);
    compare(&mut c, &frame(&mut t, 7., 7));
    compare(&mut c, &frame(&mut t, 8., 8));
    assert_eq!((c.stats().stores, c.stats().hits), (3, 3));
    assert_eq!(c.snapshot_address(), allocation);
    let mut fresh = listing(Some(BG), true);
    compare(&mut c, &frame(&mut fresh, 0., 0));
    assert_eq!(c.stats().hits, 3);
}
#[test]
fn missing_background_cheap_content_fractional_pans_and_jumps_stay_direct() {
    for (bg, rich, step) in [
        (None, true, 1.),
        (Some(BG), false, 1.),
        (Some(BG), true, 0.125),
        (Some(BG), true, 220.),
    ] {
        let mut t = listing(bg, rich);
        let mut c = PortCache::default();
        for i in 0..8 {
            compare(&mut c, &frame(&mut t, step * i as f64, i));
        }
        assert_eq!((c.stats().stores, c.stats().hits), (0, 0));
    }
}
#[test]
fn a_hidden_edit_is_checked_against_the_stored_contributors_on_return() {
    let mut t = listing(Some(BG), true);
    let mut c = PortCache::default();
    for (serial, dy) in [0., 1., 2., 400.].into_iter().enumerate() {
        compare(&mut c, &frame(&mut t, dy, serial as u64));
    }
    let before = c.stats();
    assert_eq!((before.hits, before.stores), (1, 1));
    t.patch(&set(15, 5, text("edited while outside"))).unwrap();
    compare(&mut c, &frame(&mut t, 3., 4));
    assert_eq!(c.stats().hits, before.hits);
}

#[test]
fn transformed_or_isolated_rows_and_oversize_ports_use_direct_replay() {
    for field in [number(33, 8.), number(35, 0.5)] {
        let mut t = listing(Some(BG), true);
        let mut c = PortCache::default();
        t.patch(&set(14, 4, block(&[px(1, 340.), px(2, 20.), field])))
            .unwrap();
        for i in 0..4 {
            compare(&mut c, &frame(&mut t, i as f64, i));
        }
        assert_eq!(c.stats().stores, 0);
    }
    let mut t = listing(Some(BG), true);
    t.patch(&set(
        1,
        3,
        block(&[px(1, 2800.), px(2, 200.), vec![7, 1], color(BG)]),
    ))
    .unwrap();
    let mut c = PortCache::default();
    for i in 0..3 {
        if i != 0 {
            move_to(&mut t, 1, i as f64, i);
        }
        t.layout(2800., 200., 1.).unwrap();
        assert!(t.collect_if_available());
        compare(&mut c, &t.seal().unwrap());
    }
    assert_eq!(c.stats().candidates, 0);
}

#[test]
fn forward_reverse_and_reordered_rows_match_direct() {
    let mut t = listing(Some(BG), true);
    let mut c = PortCache::default();
    for (i, dy) in [
        0., 1., 2., 16., 17., 18., 30., 70., 100., 180., 181., 182., 50., 48., 46., 45.,
    ]
    .into_iter()
    .enumerate()
    {
        compare(&mut c, &frame(&mut t, dy, i as u64));
    }
    let hits = c.stats().hits;
    assert!(hits > 4);
    let mut ids = (10..330).step_by(2).collect::<Vec<_>>();
    ids.swap(4, 5);
    t.patch(&order(1, 3, &ids)).unwrap();
    compare(&mut c, &frame(&mut t, 44., 16));
    assert_eq!(c.stats().hits, hits);
}

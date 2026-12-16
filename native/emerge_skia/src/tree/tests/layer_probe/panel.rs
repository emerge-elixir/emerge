use super::*;
use std::cell::RefCell;

// Exercise the real GPU replay dispatcher without requiring a driver. The
// hardware test separately checks acquired exports and owner accounting.
#[derive(Default)]
struct Check {
    cache: PortCache,
    painter: GeometryPainter,
    direct: GeometryPainter,
}
impl Check {
    fn draw(&mut self, scene: &Scene, clipped: bool) -> (u64, u64) {
        let pixels = |painter: &mut GeometryPainter, cache: Option<&mut PortCache>| {
            let mut s = skia_safe::surfaces::raster_n32_premul((1200, 960)).unwrap();
            let target = RefCell::new(s.clone());
            let canvas = s.canvas();
            if clipped {
                canvas.clip_rect(skia_safe::Rect::from_wh(500., 600.), None, false);
            }
            if let Some(cache) = cache {
                painter
                    .record_port(
                        canvas,
                        scene,
                        cache,
                        false,
                        Some(&|r, renewal, buffer| {
                            assert!(!renewal && buffer.is_none());
                            PortCapture::Replace(
                                target.borrow_mut().image_snapshot_with_bounds(r).unwrap(),
                            )
                        }),
                    )
                    .unwrap();
            } else {
                painter.record(canvas, scene).unwrap();
            }
            let info = canvas.image_info();
            let mut bytes = vec![0; info.compute_min_byte_size()];
            assert!(canvas.read_pixels(&info, &mut bytes, info.min_row_bytes(), (0, 0)));
            bytes
        };
        assert!(pixels(&mut self.direct, None) == pixels(&mut self.painter, Some(&mut self.cache)));
        let s = self.cache.stats();
        (s.stores, s.hits)
    }
}
fn next(t: &mut Tree, file: &str) -> Scene {
    let path = format!("../../bench/renderer/{file}");
    t.patch(&std::fs::read(path).unwrap()).unwrap();
    t.refresh(1200., 960., 1.).unwrap();
    t.seal().unwrap()
}
#[test]
fn automatic_panel_requires_complete_matching_draws_and_preserves_input() {
    let mut t = Tree::for_session(0);
    let mut check = Check::default();
    let first = next(&mut t, "panel.emrg");
    assert!(first.flat.is_some());
    assert_eq!(check.draw(&first, true), (0, 0));
    let second = next(&mut t, "counter.patch");
    assert_eq!(second.flat, first.flat);
    assert_eq!(check.draw(&second, false), (0, 0));
    assert_eq!(check.draw(&second, false), (0, 0));
    assert_eq!(check.draw(&next(&mut t, "counter.undo"), false), (1, 0));
    let hit = next(&mut t, "callback.patch");
    assert!(hit.hits.target_at(hit.viewport, 60., 10.).is_some());
    assert_eq!(check.draw(&hit, false), (1, 0));
    assert_eq!(check.draw(&next(&mut t, "counter.patch"), false), (1, 1));
    assert_eq!(check.draw(&first, false), (1, 1));
    assert_eq!(check.draw(&next(&mut t, "counter.undo"), false), (1, 2));
    let edit = next(&mut t, "label.patch");
    assert_ne!(edit.flat, first.flat);
    assert_eq!(check.draw(&edit, false), (1, 2));
    let mut replacement = Tree::for_session(0);
    let fresh = next(&mut replacement, "panel.emrg");
    assert_ne!(first.flat, fresh.flat);
    assert_eq!(check.draw(&fresh, false), (1, 2));
}

#[test]
fn varying_prefix_and_suffix_do_not_enter_the_panel_snapshot() {
    let mut t = Tree::for_session(0);
    let ids = (10..22).collect::<Vec<_>>();
    let label = "The complete contents of this label must remain stable";
    let root = [px(1, 1200.), px(2, 960.)];
    let nodes = [
        node(1, 1, block(&root), &[2, 4, 6]),
        node(2, 4, block(&[px(1, 60.), px(2, 40.)]), &[3]),
        node(3, 5, text("01"), &[]),
        node(4, 3, block(&[px(1, 680.), px(2, 360.)]), &ids),
        node(6, 5, text("live"), &[]),
    ]
    .into_iter()
    .chain(ids.iter().map(|&id| node(id, 5, text(label), &[])))
    .collect::<Vec<_>>();
    t.upload(&upload(&nodes)).unwrap();
    let mut check = Check::default();
    let mut draw = |t: &mut Tree| {
        t.refresh(1200., 960., 1.).unwrap();
        check.draw(&t.seal().unwrap(), false)
    };
    assert_eq!(draw(&mut t), (0, 0));
    t.patch(&set(3, 5, text("02"))).unwrap();
    assert_eq!(draw(&mut t), (1, 0));
    t.patch(&set(6, 5, text("changed"))).unwrap();
    assert_eq!(draw(&mut t), (1, 1));
    t.patch(&set(
        1,
        1,
        block(&[px(1, 1200.), px(2, 960.), color([12, 90, 33])]),
    ))
    .unwrap();
    assert_eq!(draw(&mut t), (1, 1));
    t.patch(&set(6, 5, text("still live"))).unwrap();
    assert_eq!(draw(&mut t), (1, 1));
    t.patch(&set(1, 1, block(&root))).unwrap();
    assert_eq!(draw(&mut t), (1, 1));
    t.patch(&set(
        4,
        3,
        block(&[px(1, 680.), px(2, 360.), number(16, 13.)]),
    ))
    .unwrap();
    assert_eq!(draw(&mut t), (1, 1));
}

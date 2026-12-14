use super::*;
use crate::tree::tests::{
    images::{GRID, WIDE, load, loader, path},
    motion::keyframes,
};
use std::time::{Duration, Instant};

const OTHER: &str = "test_assets/alpha_inverse.png";
fn art(file: &str) -> Bytes {
    block(&[path(file), px(2, 18.), vec![40, 1]])
}
fn row(file: &str, animated: bool, width: Bytes) -> Bytes {
    let run = animated.then(|| {
        keyframes(
            &[block(&[px(1, 20.)]), block(&[vec![1, 0]])],
            1000.,
            "linear",
            &[0],
        )
    });
    let item = |w, ink, run: Option<Bytes>| {
        block(
            &[w, px(2, 32.), vec![40, 1], color(ink)]
                .into_iter()
                .chain(run)
                .collect::<Vec<_>>(),
        )
    };
    upload(&[
        node(
            1,
            2,
            block(&[
                px(1, 320.),
                px(2, 48.),
                number(16, 22.),
                b"\x12\x01\x00\x05local".to_vec(),
            ]),
            &[2, 3, 4, 5],
        ),
        node(2, 4, item(width, [255, 0, 0], run), &[]),
        node(3, 5, text("iii WWW"), &[]),
        node(4, 9, art(file), &[]),
        node(5, 4, item(vec![1, 0], [0, 0, 255], None), &[]),
    ])
}
fn cold(p: &Publisher, file: &str, width: Bytes) -> Tree {
    let mut t = Tree::for_session(0);
    let mut w = Publisher::new(0);
    w.set_fonts(p.fonts().clone());
    w.apply(&row(file, false, width), 1.)
        .unwrap()
        .install(&mut t);
    load(&mut t, &mut loader());
    t.refresh(320., 48., 1.).unwrap();
    t
}
fn compare(t: &mut Tree, mut plain: Tree, now: Instant) -> Scene {
    t.sample_motion(now);
    t.refresh(320., 48., 1.).unwrap();
    for (id, r) in plain.frames() {
        assert_eq!(t.layers.frames[t.elements.ids[&id]], r, "frame {id}");
    }
    let s = t.seal().unwrap();
    let expected = plain.seal().unwrap();
    assert!(s.rasterize().unwrap() == expected.rasterize().unwrap());
    for i in 0..320 {
        let pick = |s: &Scene| {
            s.hits
                .target_at(s.viewport, i as f32 + 0.5, 4.)
                .map(|v| (v.1, v.2, v.3))
        };
        assert_eq!(pick(&s), pick(&expected));
    }
    s
}
#[test]
fn a_late_face_and_image_at_release_reprice_only_the_ordinary_remaining_space() {
    for (face, image) in [(true, false), (false, true), (true, true)] {
        let storage = storage::Storage::default();
        let mut p = Publisher::with_storage(0, storage.clone());
        let mut t = Tree::for_session(0);
        let mut l = loader();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        p.apply(&row(GRID, true, vec![1, 0]), 1.)
            .unwrap()
            .install_at(&mut t, start);
        load(&mut t, &mut l);
        compare(&mut t, cold(&p, GRID, px(1, 20.)), start);
        t.motion_endpoints().observe(start);
        let width = |t: &Tree, id| t.layers.frames[t.elements.ids[&id]].width;
        let goal = width(&cold(&p, GRID, vec![1, 0]), 2);
        let half = px(1, f64::from((20. + goal) / 2.));
        let a = compare(&mut t, cold(&p, GRID, half.clone()), at(500));
        t.motion_endpoints().observe(at(500));
        let pinned = a.rasterize().unwrap();
        let label = width(&t, 3);
        p.apply(&set(4, 9, art(OTHER)), 1.)
            .unwrap()
            .install_at(&mut t, at(500));
        load(&mut t, &mut l);
        let b = compare(&mut t, cold(&p, OTHER, half), at(500));
        let changed = b.rasterize().unwrap();
        assert!(pinned != changed);
        t.motion_endpoints().observe(at(500));
        if image {
            p.apply(&set(4, 9, art(WIDE)), 1.)
                .unwrap()
                .install_at(&mut t, at(1000));
            load(&mut t, &mut l);
        }
        if face {
            let d = prepare(&mut p, LOBSTER, &storage.media).unwrap();
            publish(&mut p, d).install_at(&mut t, at(1000));
        }
        let file = if image { WIDE } else { OTHER };
        for ms in [1000, 1010, 1050] {
            let terminal = compare(&mut t, cold(&p, file, vec![1, 0]), at(ms));
            assert_eq!(width(&t, 2), width(&t, 5));
            assert_eq!(width(&t, 3) != label, face);
            assert_eq!(width(&t, 4), if image { 36. } else { 30. });
            if ms == 1000 {
                drop(terminal);
                assert!(t.motion_active());
            } else {
                t.motion_endpoints().observe(at(ms));
                assert!(!t.motion_active());
            }
        }
        assert!(pinned == a.rasterize().unwrap() && changed == b.rasterize().unwrap());
    }
}

#[test]
fn a_refused_font_deadline_retries_with_the_new_face_even_when_the_box_is_unchanged() {
    let root = |combined| {
        if combined {
            block(&[vec![1, 0], px(2, 60.), boundaries::uniform(3, 10.)])
        } else {
            block(&[px(1, 600.), px(2, 60.)])
        }
    };
    let wire = |combined, animated: bool| {
        let fill = || vec![1, 0];
        let keys = || keyframes(&[block(&[fill()]), block(&[fill()])], 1000., "linear", &[0]);
        let fields = [fill(), px(2, 40.), vec![40, 1], color([255, 0, 0])];
        upload(&[
            node(1, 1, root(combined), &[2, 3]),
            node(
                2,
                4,
                block(
                    &fields
                        .into_iter()
                        .chain(animated.then(keys))
                        .collect::<Vec<_>>(),
                ),
                &[4],
            ),
            node(
                3,
                4,
                block(&[fill(), px(2, 40.), vec![40, 1], color([0, 0, 255])]),
                &[],
            ),
            node(
                4,
                5,
                block(&[
                    fill(),
                    px(2, 40.),
                    number(16, 24.),
                    b"\x12\x01\x00\x05local".to_vec(),
                    vec![17, 0, 255, 255, 255],
                    text("Wavy raster")[2..].to_vec(),
                ]),
                &[],
            ),
        ])
    };
    for combined in [false, true] {
        let storage = storage::Storage::default();
        let mut p = Publisher::with_storage(0, storage.clone());
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        let end = start + Duration::from_secs(1);
        p.apply(&wire(false, true), 1.)
            .unwrap()
            .install_at(&mut t, start);
        t.sample_motion(start);
        t.refresh(600., 60., 1.).unwrap();
        drop(t.seal().unwrap());
        t.motion_endpoints().observe(start);
        let before = end - Duration::from_micros(1);
        t.sample_motion(before);
        t.refresh(600., 60., 1.).unwrap();
        let old = t.seal().unwrap();
        t.motion_endpoints().observe(before);
        assert!(t.motion_active());
        let pin = old.rasterize().unwrap();
        let label = t.layers.frames[t.elements.ids[&4]];
        let d = prepare(&mut p, LOBSTER, &storage.media).unwrap();
        publish(&mut p, d).install_at(&mut t, end);
        let (w, h, scale) = if combined {
            p.apply(&set(1, 1, root(true)), 2.)
                .unwrap()
                .install_at(&mut t, end);
            (800., 120., 2.)
        } else {
            (600., 60., 1.)
        };
        t.sample_motion(end);
        assert!(t.layout(w, h, f32::MAX).is_err());
        assert!(old.rasterize().unwrap() == pin);
        assert!(t.motion_active());
        let mut cold = Tree::for_session(0);
        let mut writer = Publisher::new(0);
        writer.set_fonts(p.fonts().clone());
        writer
            .apply(&wire(combined, false), scale)
            .unwrap()
            .install(&mut cold);
        cold.refresh(w, h, scale).unwrap();
        let plain = cold.seal().unwrap();
        t.sample_motion(end);
        t.refresh(w, h, scale).unwrap();
        let s = t.seal().unwrap();
        let pixels = s.rasterize().unwrap();
        assert!(pixels == plain.rasterize().unwrap());
        for (id, f) in cold.frames() {
            assert_eq!(t.layers.frames[t.elements.ids[&id]], f);
        }
        let current = t.layers.frames[t.elements.ids[&4]];
        if combined {
            assert_eq!((current.x, current.y, current.width), (20., 20., 380.));
        } else {
            assert_eq!(label, current);
            assert!(pixels != pin);
        }
        for i in 0..w as usize {
            let pick = |s: &Scene| {
                s.hits
                    .target_at(s.viewport, i as f32 + 0.5, 30.)
                    .map(|(_, id, u, v)| (id, u, v))
            };
            assert_eq!(pick(&s), pick(&plain));
        }
        s.size_frame.observe(end);
        t.motion_endpoints().observe(end);
        assert!(!t.motion_active());
        assert!(old.rasterize().unwrap() == pin);
    }
}

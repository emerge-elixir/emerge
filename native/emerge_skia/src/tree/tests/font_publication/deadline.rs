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

use super::*;
use crate::video_frames::Registry;

fn port(radius: f64) -> Bytes {
    block(&[
        px(1, 80.),
        px(2, 48.),
        vec![7, 1],
        [13, 0].into_iter().chain(radius.to_be_bytes()).collect(),
        vec![40, 1],
    ])
}
fn art(click: bool) -> Bytes {
    block(&[
        px(1, 80.),
        px(2, 48.),
        images::path(images::GRID),
        color([20, 50, 80]),
        vec![40, u8::from(click)],
    ])
}
fn panel(radius: f64, click: bool) -> Bytes {
    upload(&[
        node(1, 1, block(&[px(1, 180.), px(2, 48.)]), &[2, 5]),
        node(2, 3, port(radius), &[3, 6, 4]),
        node(6, 4, block(&[px(1, 80.), px(2, 240.)]), &[]),
        node(3, 9, art(click), &[]),
        node(4, 4, nearby::chip(80., 48., [0, 255, 0], true), &[]),
        node(5, 5, text("static"), &[]),
    ])
}
const OTHER: &str = "test_assets/alpha_inverse.png";
fn generation(t: &mut Tree, file: &str) {
    // Same logical path and ticket; simulate new bytes supplied by the file worker.
    let (ticket, _) = t.next_image().unwrap();
    let source = images::loader().load(file.to_string());
    assert!(t.complete_image(&ticket, source));
}
fn compare(r: &mut Raster, radius: f64, click: bool, file: &str, away: bool, reuse: bool) {
    let mut cold = Raster::default();
    cold.tree.upload(&panel(radius, click)).unwrap();
    generation(&mut cold.tree, file);
    draw(&mut cold);
    if away {
        assert!(scrolling::set_input(&mut cold.tree, 2, [0., 1.], 1, None));
        draw(&mut cold);
    }
    r.prepare(180., 170., 1.)
        .unwrap()
        .submit(|pixels, reused| {
            assert_eq!(reuse, reused, "{radius} {click} {file} {away}");
            assert!(pixels == cold.pixels());
            Ok(())
        })
        .unwrap();
    for (id, rect) in cold.tree.frames() {
        assert_eq!(bounds(r, id), rect);
    }
    for x in [0.5, 2., 18., 74., 100.] {
        for y in [0.5, 4., 24., 47.] {
            assert_eq!(r.hit_at(x, y), cold.hit_at(x, y));
        }
    }
    assert!(!ran(r, Measure, 5) && !ran(r, Reflow, 5));
    assert!(!ran(r, Measure, 3) && !ran(r, Reflow, 3));
}
#[test]
fn a_warm_port_separates_clip_retry_route_generation_and_reexposure() {
    let mut r = Raster::default();
    r.tree.upload(&panel(0., true)).unwrap();
    generation(&mut r.tree, images::GRID);
    let initial = draw(&mut r).to_vec();
    compare(&mut r, 0., true, images::GRID, false, true);
    r.tree.patch(&set(2, 3, port(16.))).unwrap();
    assert!(
        r.prepare(180., 170., 1.)
            .unwrap()
            .submit(|pixels, reuse| {
                assert!(!reuse && pixels != initial);
                Err("lost".into())
            })
            .is_err()
    );
    assert!(r.pixels() == initial);
    assert_eq!(r.hit_at(1., 1.).unwrap().0, 3);
    compare(&mut r, 16., true, images::GRID, false, false);
    assert_ne!(r.hit_at(1., 1.).map(|p| p.0), Some(3));
    assert_eq!(r.hit_at(20., 20.).unwrap().0, 3);
    r.tree.patch(&set(3, 9, art(false))).unwrap();
    compare(&mut r, 16., false, images::GRID, false, true);
    assert_eq!(r.hit_at(20., 20.).unwrap().0, 2);
    r.tree.refresh_images();
    generation(&mut r.tree, OTHER);
    compare(&mut r, 16., false, OTHER, false, false);
    assert!(scrolling::set_input(&mut r.tree, 2, [0., 1.], 1, None));
    compare(&mut r, 16., false, OTHER, true, false);
    assert_eq!(r.hit_at(20., 20.).unwrap().0, 4);
    r.tree.refresh_images();
    generation(&mut r.tree, images::GRID);
    compare(&mut r, 16., false, images::GRID, true, true);
    assert!(scrolling::set_input(&mut r.tree, 2, [0., 0.], 2, None));
    compare(&mut r, 16., false, images::GRID, false, false);
}

fn camera(x: f64, moving: bool) -> Bytes {
    let offset = if moving {
        motion::keyframes(
            &[block(&[number(31, 0.)]), block(&[number(31, 32.)])],
            1000.,
            "linear",
            &[0],
        )
    } else {
        number(31, x)
    };
    upload(&[
        nearby::mounted(
            node(1, 4, nearby::chip(120., 48., [12, 34, 56], true), &[2]),
            &[(6, 3)],
        ),
        node(2, 5, text("static label"), &[]),
        node(
            3,
            3,
            block(&[
                px(1, 40.),
                px(2, 40.),
                [13, 0].into_iter().chain(12f64.to_be_bytes()).collect(),
                offset,
            ]),
            &[4],
        ),
        node(
            4,
            11,
            block(&[px(1, 40.), px(2, 40.), vec![62, 0, 1, b'v'], vec![40, 1]]),
            &[],
        ),
    ])
}
fn feed(reg: &mut Registry, rgba: [u8; 4]) {
    use skia_safe::{AlphaType, ColorType, Data, ImageInfo, images};
    let image = images::raster_from_data(
        &ImageInfo::new((1, 1), ColorType::RGBA8888, AlphaType::Opaque, None),
        Data::new_copy(&rgba),
        4,
    )
    .unwrap();
    let ticket = reg.ticket("v").unwrap();
    assert!(reg.replace("v", ticket, image));
}
fn sample(scene: &Scene, reg: &mut Registry, rgba: [u8; 4]) -> (Scene, Vec<u8>) {
    feed(reg, rgba);
    let mut draw = scene.clone();
    draw.video = Some(reg.snapshot());
    assert!(!draw.same_drawing(scene));
    let pixels = draw.rasterize().unwrap();
    reg.install(draw.video.as_deref(), |_| panic!("target lost"));
    draw.video = Some(reg.pinned());
    (draw, pixels)
}
#[test]
fn a_moving_nearby_camera_reads_new_frames_without_relaying_out_static_ink() {
    use std::time::{Duration, Instant};
    let mut reg = Registry::default();
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    Publisher::new(0)
        .apply(&camera(0., true), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let mut pinned = None;
    for (ms, x) in [(0, 0.), (500, 16.), (1000, 32.)] {
        let now = start + Duration::from_millis(ms);
        t.sample_motion(now);
        t.refresh(120., 48., 1.).unwrap();
        if ms > 0 {
            assert!(
                !t.layers
                    .trace
                    .iter()
                    .any(|&(pass, _, _)| matches!(pass, Measure | Reflow))
            );
        }
        let mut scene = t.seal().unwrap();
        let mut cold = Tree::default();
        cold.upload(&camera(x, false)).unwrap();
        cold.refresh(120., 48., 1.).unwrap();
        let mut plain = cold.seal().unwrap();
        scene.video = Some(reg.snapshot());
        scene.rasterize().unwrap();
        reg.install(scene.video.as_deref(), |_| panic!("target lost"));
        t.motion_endpoints().observe(now);
        let (red, a) = sample(&scene, &mut reg, [255, 0, 0, 255]);
        let (blue, b) = sample(&scene, &mut reg, [0, 0, 255, 255]);
        plain.video = Some(reg.snapshot());
        assert!(b == plain.rasterize().unwrap());
        let x = x as usize;
        for (i, (old, new)) in a
            .as_chunks::<4>()
            .0
            .iter()
            .zip(b.as_chunks::<4>().0)
            .enumerate()
        {
            let (u, v) = (i % 120, i / 120);
            if !(x..x + 40).contains(&u) || v >= 40 || (u == x && v == 0) {
                assert_eq!(old, new);
            }
            if (x + 12..x + 28).contains(&u) && (12..28).contains(&v) {
                assert_eq!(*old, [255, 0, 0, 255]);
                assert_eq!(*new, [0, 0, 255, 255]);
            }
        }
        for u in 0..120 {
            let pick = |s: &Scene| {
                s.hits
                    .target_at(s.viewport, u as f32 + 0.5, 20.)
                    .map(|v| (v.1, v.2, v.3))
            };
            assert_eq!(pick(&blue), pick(&plain));
            assert_eq!(
                pick(&blue).unwrap().0,
                if (x..x + 40).contains(&u) { 4 } else { 1 }
            );
        }
        assert!(a == red.rasterize().unwrap());
        pinned.get_or_insert((red, a));
    }
    let (old, pixels) = pinned.unwrap();
    assert!(pixels == old.rasterize().unwrap());
    assert!(!t.motion_active());
}

fn camera_slider(width: f64, fill: f64) -> Bytes {
    block(&[
        px(1, width),
        px(2, 24.),
        number(80, 0.),
        number(81, width - 20.),
        number(82, fill),
        number(83, 1.),
    ])
}

fn camera_console() -> Bytes {
    let band =
        |w, h, x, y, ink| block(&[px(1, w), px(2, h), number(31, x), number(32, y), color(ink)]);
    let rack = block(&[
        px(1, 800.),
        px(2, 240.),
        vec![6, 2],
        number(4, 6.),
        boundaries::corners(3, [20., 0., 0., 40.]),
        color([20, 28, 38]),
    ]);
    let sliders = [10, 20, 30, 40, 50, 60];
    let nodes = [
        nearby::mounted(
            node(1, 4, nearby::chip(800., 600., [8, 12, 18], false), &[2]),
            &[(6, 3), (6, 4)],
        ),
        node(
            2,
            11,
            block(&[vec![1, 0], vec![2, 0], vec![62, 0, 1, b'v'], vec![54, 1]]),
            &[],
        ),
        node(3, 4, nearby::chip(800., 80., [16, 24, 34], false), &[]),
        nearby::mounted(node(4, 3, rack, &sliders), &[(6, 5), (6, 6), (6, 7)]),
        node(5, 4, band(120., 18., 360., 12., [160, 32, 32]), &[]),
        node(6, 4, band(90., 28., 500., 80., [32, 160, 32]), &[]),
        node(7, 4, band(120., 18., 620., 210., [32, 32, 160]), &[]),
    ];
    let controls = sliders.into_iter().enumerate().flat_map(|(i, id)| {
        let n = i as u8;
        let rail = |id, ink| node(id, 4, block(&[px(2, 8.), color(ink)]), &[]);
        [
            node(id, 13, camera_slider(300., 170.), &[id + 1, id + 2, id + 3]),
            rail(id + 1, [32, n, 0]),
            rail(id + 2, [0, 32, n]),
            node(
                id + 3,
                4,
                nearby::chip(20., 20., [0, 0, 32 + n], false),
                &[],
            ),
        ]
    });
    upload(&nodes.into_iter().chain(controls).collect::<Vec<_>>())
}

#[test]
fn camera_only_redraws_share_the_console_and_a_slider_edit_leaves_five_peers_alone() {
    use std::sync::Arc;
    let mut t = Tree::for_session(0);
    let mut w = Publisher::new(0);
    let mut reg = Registry::default();
    w.apply(&camera_console(), 1.).unwrap().install(&mut t);
    let seal = |t: &mut Tree| {
        t.refresh(800., 600., 1.).unwrap();
        t.seal().unwrap()
    };
    let mut cold = seal(&mut t);
    cold.video = Some(reg.snapshot());
    cold.rasterize().unwrap();
    reg.install(cold.video.as_deref(), |_| panic!("target lost"));
    let warm = seal(&mut t);
    assert!(t.layers.trace.is_empty());
    assert!(Arc::ptr_eq(&cold.drawing, &warm.drawing));
    let red = [255, 0, 0, 255];
    let blue = [0, 0, 255, 255];
    let (old, a) = sample(&warm, &mut reg, red);
    let (_, b) = sample(&warm, &mut reg, blue);
    let at = |p: &[u8], x: usize, y: usize| p.as_chunks::<4>().0[y * 800 + x];
    let changed_feed = |a: &[u8], b: &[u8], before, after| {
        for (i, (x, y)) in a
            .as_chunks::<4>()
            .0
            .iter()
            .zip(b.as_chunks::<4>().0)
            .enumerate()
        {
            if (80..360).contains(&(i / 800)) {
                assert_eq!((*x, *y), (before, after));
            } else {
                assert_eq!(x, y);
            }
        }
    };
    changed_feed(&a, &b, red, blue);
    assert_eq!(at(&a, 400, 40), [16, 24, 34, 255]);
    assert_eq!(at(&a, 400, 380), [160, 32, 32, 255]);
    assert_eq!(at(&a, 540, 450), [32, 160, 32, 255]);
    assert_eq!(at(&a, 660, 580), [32, 32, 160, 255]);
    for i in 0..6 {
        let y = 392 + 30 * i;
        assert_eq!(at(&b, 80, y), [0, 32, i as u8, 255]);
        assert_eq!(at(&b, 220, y), [0, 0, 32 + i as u8, 255]);
        assert_eq!(at(&b, 300, y), [32, i as u8, 0, 255]);
    }
    w.apply(&set(30, 13, camera_slider(295., 177.)), 1.)
        .unwrap()
        .install(&mut t);
    let changed = seal(&mut t);
    // Only the affected subtree and its two ancestors may run passes.
    assert!(
        t.layers
            .trace
            .iter()
            .all(|&(_, id, _)| matches!(id, 1 | 4 | 30..=33)),
        "{:?}",
        t.layers.trace
    );
    for (scene, track, fill) in [(&warm, 280., 170.), (&changed, 275., 177.)] {
        let nav = scene.navigation.as_ref().unwrap();
        let key = scene
            .hits
            .listener_at(scene.viewport, 220., 452.)
            .unwrap()
            .key;
        assert_eq!(nav.slider(key).unwrap().1, [10., track]);
        assert_eq!(
            scene
                .hits
                .listener_at(scene.viewport, 50. + fill, 452.)
                .unwrap()
                .local,
            [10. + f64::from(fill), 12.]
        );
    }

    let (_, c) = sample(&changed, &mut reg, blue);
    for (i, (x, y)) in b
        .as_chunks::<4>()
        .0
        .iter()
        .zip(c.as_chunks::<4>().0)
        .enumerate()
    {
        if !(40..340).contains(&(i % 800)) || !(440..464).contains(&(i / 800)) {
            assert_eq!(x, y);
        }
    }
    assert_eq!(at(&b, 211, 452), [0, 0, 34, 255]);
    assert_eq!(at(&b, 329, 452), [32, 2, 0, 255]);
    assert_eq!(at(&c, 211, 452), [0, 32, 2, 255]);
    assert_eq!(at(&c, 236, 452), [0, 0, 34, 255]);
    assert_eq!(at(&c, 329, 452), [20, 28, 38, 255]);
    let pick = |s: &Scene| s.hits.listener_at(s.viewport, 338., 452.).map(|l| l.local);
    assert_eq!(pick(&old), Some([298., 12.]));
    assert_eq!(pick(&changed), None);
    let (_, d) = sample(&changed, &mut reg, red);
    changed_feed(&c, &d, blue, red);
    assert!(old.rasterize().unwrap() == a);
}

//! Drive the same failed output opportunity through layout, release and cleanup.
use super::*;
use crate::session::TestClock;

fn frame(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(800., 20., 1.).unwrap();
    t.seal().unwrap()
}
fn install(t: &Tree, s: &paint::Scene, at: Instant) {
    s.size_frame.observe(at);
    t.motion_endpoints().observe(at);
}
fn check(s: &paint::Scene, width: f32, room: usize, red: u8) {
    let pixels = s.rasterize().unwrap();
    for x in 0..800 {
        let u = x as f32 + 0.5;
        let hit = s.hits.target_at(s.viewport, u, 2.5);
        let pixel = pixels.as_chunks::<4>().0[x];
        if x >= room {
            assert_eq!((pixel, hit), ([0; 4], None));
            continue;
        }
        let (id, origin, rgb) = if u < width {
            let r = if x < 20 { red } else { 0 };
            (2, 0., [r, 255 - r, 0, 255])
        } else {
            (3, width, [0, 0, 255, 255])
        };
        assert_eq!(pixel, rgb, "at {x}");
        let (_, target, local, y) = hit.unwrap();
        assert_eq!((target, y), (id, 2.5));
        assert!((local - f64::from(u - origin)).abs() < 0.001);
    }
}
#[test]
fn a_failed_joint_release_retries_one_opportunity_without_acknowledging_the_front_exit() {
    for ghost in [false, true] {
        for resize in [false, true] {
            for persistent in [false, true] {
                release(ghost, resize, persistent, 999_999, 449.99985);
                if resize {
                    release(ghost, resize, persistent, 600_000, 390.);
                }
            }
        }
    }
}
fn release(ghost: bool, resize: bool, persistent: bool, last_us: u64, source: f32) {
    let start = Instant::now();
    let ms = |n| start + Duration::from_millis(n);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let row = |w| block(&[px(1, w), px(2, 20.)]);
    let owner = |width| {
        node(
            2,
            4,
            block(&[
                width,
                px(2, 20.),
                color([0, 255, 0]),
                vec![40, 1],
                sidebar::policy("width", 1000., "linear"),
            ]),
            &[],
        )
    };
    let root = node(1, 1, row(600.), &[2, 3]);
    let root = if ghost {
        nearby::mounted(root, &[(6, 4)])
    } else {
        root
    };
    let front = || {
        node(
            4,
            4,
            bar(&[exit(scalar_spec(35, &[1., 0.5], 1000., "linear", &[0]))]),
            &[],
        )
    };
    let peer = node(
        3,
        4,
        block(&[vec![1, 0], px(2, 20.), color([0, 0, 255]), vec![40, 1]]),
        &[],
    );
    let wire = upload(
        &[root, owner(vec![1, 0]), peer]
            .into_iter()
            .chain(ghost.then(front))
            .collect::<Vec<_>>(),
    );
    p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
    let first = frame(&mut t, start);
    install(&t, &first, start);
    assert_eq!(
        first.hits.target_at(first.viewport, 2., 2.).unwrap().1,
        if ghost { 4 } else { 2 }
    );
    let triple = [vec![1, 3], 3f64.to_be_bytes().to_vec()].concat();
    let edit = patch(1, 1, &[edges(1, 1, &[2, 3]), owner(triple)]);
    p.apply_with_frame(&edit, 1., None, first.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, start);
    drop(first);
    let red = |r| if ghost { r } else { 0 };
    for (n, width, r) in [(0, 300., 255), (500, 375., 191)] {
        let s = frame(&mut t, ms(n));
        check(&s, width, 600, red(r));
        install(&t, &s, ms(n));
    }
    let before = start + Duration::from_micros(last_us);
    let last_red = red(if last_us == 600_000 { 179 } else { 128 });
    let old = frame(&mut t, before);
    install(&t, &old, before);
    check(&old, source, 600, last_red);
    let pin = old.rasterize().unwrap();
    if resize {
        p.apply(&set(1, 1, row(800.)), 1.)
            .unwrap()
            .install_at(&mut t, ms(1000));
    }
    let mut clock = TestClock::default();
    clock.reset(1);
    clock.progress(ms(1000) - clock.period(), None);
    let opportunity = clock.opportunity();
    let attempts = (1000..if persistent { 2000 } else { 1001 })
        .filter(|&n| {
            let now = ms(n);
            let (tick, _) = clock.poll(t.motion_active(), now, Some(now));
            let Some(tick) = tick else { return false };
            assert_eq!(tick.opportunity_id, opportunity);
            assert_eq!(tick.sample_at, now);
            t.sample_motion(tick.sample_at);
            assert!(t.layout(800., 20., f32::MAX).is_err());
            assert!(clock.failed(Some(tick), now).is_some());
            assert!(!p.has_finished_exit());
            assert!(t.motion_active());
            assert!(old.rasterize().unwrap() == pin);
            check(&old, source, 600, last_red);
            true
        })
        .collect::<Vec<_>>();
    let (due, expected): (u64, &[u64]) = if persistent {
        (2240, &[1000, 1016, 1048, 1112, 1240, 1490, 1740, 1990])
    } else {
        (1016, &[1000])
    };
    assert_eq!(attempts, expected);
    let now = ms(due);
    let tick = clock.poll(t.motion_active(), now, Some(now)).0.unwrap();
    assert_eq!(tick.opportunity_id, opportunity);
    let s = frame(&mut t, tick.sample_at);
    let room = if resize { 800 } else { 600 };
    let resumed = if resize { source } else { 450. };
    check(&s, resumed, room, red(128));
    assert!(!p.has_finished_exit());
    install(&t, &s, now);
    clock.progress(now, None);
    assert_eq!(clock.opportunity(), opportunity + 1);
    assert_eq!(clock.failed(Some(tick), now), None);
    assert_eq!(p.has_finished_exit(), ghost);
    if ghost {
        let mut d = p.cleanup(1., None).unwrap();
        while !d.apply_slice() {}
        d.check_extent().unwrap();
        let next = d.publish();
        p.release(d, true);
        next.install_at(&mut t, now);
        p.collected();
        let clean = frame(&mut t, now);
        check(&clean, resumed, room, 0);
        install(&t, &clean, now);
        assert!(!p.has_finished_exit());
    }
    assert_eq!(t.motion_active(), resize);
    if resize {
        for (elapsed, width) in [(500, (source + 600.) / 2.), (1000, 600.)] {
            let s = frame(&mut t, ms(due + elapsed));
            check(&s, width, room, 0);
            install(&t, &s, ms(due + elapsed));
        }
    }
    assert!(!t.motion_active());
    assert_eq!(
        clock.poll(t.motion_active(), ms(10000), Some(ms(10000))),
        (None, None)
    );
    assert!(old.rasterize().unwrap() == pin);
}

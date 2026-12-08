use super::*;

fn enter() -> Bytes {
    let mut enter = keyframes(
        &[block(&[px(1, 20.)]), block(&[vec![1, 0]])],
        1000.,
        "linear",
        &[0],
    );
    enter[0] = 66;
    enter
}
fn change() -> Bytes {
    policy("width", 1000., "linear")
}
fn owner(fields: &[Bytes]) -> Bytes {
    block(&[fields, &[px(2, 20.), color([255, 0, 0]), vec![40, 1]]].concat())
}

#[test]
fn a_fill_endpoint_hands_its_installed_allocation_to_only_the_latest_width() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&row(owner(&[vec![1, 0], enter()])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    verify(&frame(&mut t, at), 20);
    t.motion_endpoints().observe(at);
    let pin = frame(&mut t, ms(250));
    verify(&pin, 90);
    p.apply(&set(2, 4, owner(&[enter(), change(), px(1, 100.)])), 1.)
        .unwrap()
        .install_at(&mut t, ms(250));
    p.apply(&set(2, 4, attrs(50., 1000.)), 1.)
        .unwrap()
        .install_at(&mut t, ms(500));
    verify(&frame(&mut t, ms(500)), 160);
    verify(&frame(&mut t, ms(1000)), 300);
    let boundary = frame(&mut t, ms(1300));
    verify(&boundary, 300);
    boundary.size_frame.observe(ms(1300));
    t.motion_endpoints().observe(ms(1300));
    assert!(t.motion_active());
    verify(&frame(&mut t, ms(1800)), 175);
    let terminal = frame(&mut t, ms(2300));
    verify(&terminal, 50);
    terminal.size_frame.observe(ms(2300));
    assert!(!t.motion_active());
    verify(&pin, 90);
}

#[test]
fn a_sparse_handoff_reads_only_the_installed_width_even_after_a_later_reoffer() {
    use crate::tree::tests::attribute_table::{record, table};
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let parent = |w| block(&[px(1, w), px(2, 20.)]);
    for late in [false, true] {
        let doc = table(
            0,
            1,
            &[
                (1, parent(600.)),
                (4, owner(&[vec![1, 0], enter()])),
                (
                    4,
                    block(&[vec![1, 0], px(2, 20.), color([0, 0, 255]), vec![40, 1]]),
                ),
            ],
            &[
                record(1, 0, 1, &[2, 3]),
                record(2, 1, 4, &[]),
                record(3, 2, 4, &[]),
            ],
        );
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
        verify(&frame(&mut t, at), 20);
        t.motion_endpoints().observe(at);
        let patch = table(
            2,
            2,
            &[(4, owner(&[change(), px(1, 50.), enter()]))],
            &[record(2, 0, 4, &[])],
        );
        if !late {
            p.apply(&patch, 1.).unwrap().install_at(&mut t, ms(250));
        }
        let old = frame(&mut t, ms(1000));
        verify(&old, 300);
        let boundary = t.motion_endpoints();
        if late {
            boundary.observe(ms(1000));
            assert!(!t.motion_active());
        }
        p.apply(&set(1, 1, parent(800.)), 1.)
            .unwrap()
            .install_at(&mut t, ms(1010));
        let wider = frame(&mut t, ms(1010));
        verify(&wider, 400);
        if late {
            t.refresh(1200., 40., 2.).unwrap();
            let installed = t.seal().unwrap();
            assert_eq!(
                installed
                    .hits
                    .target_at(installed.viewport, 804., 8.)
                    .map(|(_, id, x, y)| (id, x, y)),
                Some((3, 2., 4.))
            );
            p.apply(&set(1, 1, parent(600.)), 1.)
                .unwrap()
                .install_at(&mut t, ms(1020));
            verify(&frame(&mut t, ms(1020)), 300);
            p.apply(&patch, 1.)
                .unwrap()
                .install_with_display(&mut t, ms(1030), |k| installed.exit_frame.width(k));
            let start = frame(&mut t, ms(1100));
            verify(&start, 400);
            start.size_frame.observe(ms(1100));
            verify(&frame(&mut t, ms(1600)), 225);
        } else {
            old.size_frame.observe(ms(1100));
            boundary.observe(ms(1100));
            // Two ready terminal scenes can install before the actor runs. The first
            // acknowledgement must pair its own width with its own start time.
            wider.size_frame.observe(ms(1120));
            t.motion_endpoints().observe(ms(1120));
            assert!(t.motion_active());
            verify(&frame(&mut t, ms(1600)), 175);
        }
        verify(&old, 300);
        verify(&wider, 400);
    }
}

#[test]
fn withdrawing_a_fill_successor_retires_its_ready_width_and_clock() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for withdraw in [false, true] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&row(owner(&[px(1, 70.), change(), enter()])), 1.)
            .unwrap()
            .install_at(&mut t, at);
        verify(&frame(&mut t, at), 20);
        t.motion_endpoints().observe(at);
        p.apply(&set(2, 4, owner(&[px(1, 50.), change(), enter()])), 1.)
            .unwrap()
            .install_at(&mut t, ms(250));
        let old = frame(&mut t, ms(1000));
        verify(&old, 300);
        let retired = t.motion_endpoints();
        // Rebind the owner (same target) and reoffer before its terminal display.
        p.apply(
            &set(
                2,
                4,
                if withdraw {
                    owner(&[px(1, 70.)])
                } else {
                    owner(&[px(1, 50.), change()])
                },
            ),
            1.,
        )
        .unwrap()
        .install_at(&mut t, ms(1010));
        p.apply(&set(1, 1, block(&[px(1, 800.), px(2, 20.)])), 1.)
            .unwrap()
            .install_at(&mut t, ms(1010));
        old.size_frame.observe(ms(1200));
        retired.observe(ms(1200));
        assert!(t.motion_active());
        let new = frame(&mut t, ms(1400));
        verify(&new, 400);
        new.size_frame.observe(ms(1400));
        t.motion_endpoints().observe(ms(1400));
        assert!(t.motion_active());
        let scene = frame(&mut t, ms(1900));
        verify(&scene, if withdraw { 70 } else { 225 });
        if withdraw {
            t.motion_endpoints().observe(ms(1900));
            assert!(!t.motion_active());
        }
        verify(&old, 300);
    }
}

#[test]
fn a_first_change_after_the_fill_boundary_uses_only_the_displayed_plain_release() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for plain_shown in [false, true] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&row(owner(&[px(1, 70.), enter()])), 1.)
            .unwrap()
            .install_at(&mut t, at);
        verify(&frame(&mut t, at), 20);
        t.motion_endpoints().observe(at);
        let endpoint = frame(&mut t, ms(1000));
        verify(&endpoint, 300);
        t.motion_endpoints().observe(ms(1000));
        assert!(t.motion_active());
        let plain = frame(&mut t, ms(1010));
        verify(&plain, 70);
        let (installed, from) = if plain_shown {
            t.motion_endpoints().observe(ms(1010));
            assert!(!t.motion_active());
            (&plain, 70)
        } else {
            (&endpoint, 300)
        };
        p.apply(&set(2, 4, attrs(50., 1000.)), 1.)
            .unwrap()
            .install_with_display(&mut t, ms(1100), |k| installed.exit_frame.width(k));
        let start = frame(&mut t, ms(1300));
        verify(&start, from);
        start.size_frame.observe(ms(1300));
        verify(&frame(&mut t, ms(1800)), (from + 50) / 2);
    }
}

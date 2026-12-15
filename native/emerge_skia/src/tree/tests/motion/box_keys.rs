use super::*;

fn size(w: f64, h: f64) -> Bytes {
    block(&[px(1, w), px(2, h)])
}
fn both(start: f64, ms: f64, goal: u8, repeat: u8) -> Bytes {
    keyframes(
        &[size(start, start), block(&[vec![2, goal], vec![1, goal]])],
        ms,
        "linear",
        &[repeat],
    )
}
fn red(fields: &[Bytes]) -> Bytes {
    block(&[&[color([255, 0, 0]), vec![40, 1]][..], fields].concat())
}
fn blue() -> Bytes {
    block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]])
}
fn install(t: &Tree, s: &paint::Scene, at: Instant) {
    s.size_frame.observe(at);
    t.motion_endpoints().observe(at);
}

#[test]
fn a_joint_fill_reprices_both_axes_at_elapsed_phase_when_a_row_cell_moves_to_a_column() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let doc = |moved: bool, card| {
        upload(&[
            node(20, 3, size(600., 1000.), &[1, 10]),
            node(1, 1, size(600., 600.), if moved { &[3] } else { &[2, 3] }),
            node(
                10,
                3,
                size(400., 400.),
                if moved { &[2, 11] } else { &[11] },
            ),
            node(2, 4, card, &[]),
            node(3, 4, blue(), &[]),
            node(11, 4, blue(), &[]),
        ])
    };
    let wire = doc(false, red(&[both(40., 1000., 0, 0)]));
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
    let sample = |t: &mut Tree, ms, moved, w, h, shown| {
        let plain = doc(moved, red(&[px(1, w), px(2, h)]));
        let s = disjoint::ordinary_pose(t, at(ms), plain, [600., 1000.]);
        let y = if moved { 601. } else { 1. };
        assert_eq!(s.hits.target_at(s.viewport, 1., y).unwrap().1, 2);
        if shown {
            install(t, &s, at(ms));
        }
        s
    };
    sample(&mut t, 0, false, 40., 40., true);
    let old = sample(&mut t, 500, false, 170., 320., true);
    let pin = old.rasterize().unwrap();
    let moved = patch(
        20,
        20,
        &[
            edges(20, 3, &[1, 10]),
            edges(1, 1, &[3]),
            edges(10, 3, &[2, 11]),
        ],
    );
    p.apply(&moved, 1.).unwrap().install_at(&mut t, at(600));
    sample(&mut t, 600, true, 256., 136., false);
    sample(&mut t, 750, true, 310., 160., true);
    sample(&mut t, 1000, true, 400., 200., false);
    assert!(t.motion_active());
    sample(&mut t, 1100, true, 400., 200., true);
    assert!(!t.motion_active());
    assert!(old.rasterize().unwrap() == pin);
    let mut detached = Tree::default();
    detached.upload(&wire).unwrap();
    sample(&mut detached, 0, false, 40., 40., false);
}

#[test]
fn a_joint_parent_resolves_before_both_cell_axes_even_at_a_skipped_boundary() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for kind in [1, 3] {
        for upward in [false, true] {
            for reverse in [false, true] {
                let doc = |root, card| {
                    upload(&[
                        node(1, kind, root, if reverse { &[3, 2] } else { &[2, 3] }),
                        node(2, 4, card, &[]),
                        node(3, 4, blue(), &[]),
                    ])
                };
                let top = block(&[if upward {
                    both(200., 1000., 1, 0)
                } else {
                    both(200., 2000., 0, 1)
                }]);
                let mut p = Publisher::new(0);
                let mut t = Tree::for_session(0);
                p.apply(&doc(top, red(&[both(40., 2000., 0, u8::from(upward))])), 1.)
                    .unwrap()
                    .install_at(&mut t, start);
                for ms in [0, 500, 1000, 1750, 2100, 2500] {
                    let phase = (ms % 2000) as f64 / 2000.;
                    let room = if upward {
                        200. - 160. * (ms as f64 / 1000.).min(1.)
                    } else {
                        200. + 400. * phase
                    };
                    let u = if upward {
                        phase
                    } else {
                        (ms as f64 / 2000.).min(1.)
                    };
                    let main = 40. + (room / 2. - 40.) * u;
                    let cross = 40. + (room - 40.) * u;
                    let (w, h) = if kind == 1 {
                        (main, cross)
                    } else {
                        (cross, main)
                    };
                    let plain = doc(size(room, room), red(&[px(1, w), px(2, h)]));
                    let s = disjoint::ordinary_pose(&mut t, at(ms), plain, [600., 600.]);
                    install(&t, &s, at(ms));
                    assert!(t.motion_active());
                    assert_eq!(
                        t.elements.attrs.motion.ticking(t.elements.ids[&1]),
                        !upward || ms < 1000
                    );
                    assert_eq!(
                        t.elements.attrs.motion.ticking(t.elements.ids[&2]),
                        upward || ms < 2000
                    );
                }
            }
        }
    }
}

use super::*;
use interaction::styles::{Inbox, Selection};

fn select(t: &mut Tree, id: Attachment, mask: u8) {
    let mut selection = Selection {
        focus: (mask & 2 != 0).then_some(id),
        down: (mask & 4 != 0).then_some(id),
        ..Default::default()
    };
    if mask & 1 != 0 {
        selection.over.push(id);
    }
    let inbox = Inbox::default();
    inbox.post(&selection);
    assert!(inbox.collect(t, true));
}

fn card(width: f64, fields: Vec<Bytes>) -> Bytes {
    block(
        &[
            vec![
                px(1, width),
                px(2, 32.),
                [vec![14, 0], 2f64.to_be_bytes().to_vec()].concat(),
                vec![40, 1],
            ],
            fields,
        ]
        .concat(),
    )
}
fn doc(a: Bytes) -> Bytes {
    upload(&[node(1, 4, a, &[2]), node(2, 5, text("Ink"), &[])])
}
fn border(v: u8) -> Bytes {
    vec![15, 0, v, 80, 120]
}
fn font(v: u8) -> Bytes {
    vec![17, 0, 40, v, 120]
}
fn ink(v: u8, alpha: f64) -> Vec<Bytes> {
    vec![color([v, 0, 0]), font(v), border(v), number(35, alpha)]
}

#[test]
fn states_mask_only_their_ink_across_capture_release_and_installed_successors() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for headroom in [0, 80] {
        for paired in [false, true] {
            let (mut p, mut t) = (Publisher::new(headroom), Tree::for_session(headroom));
            let animated = |width, mount| {
                let mut fields = vec![
                    state(46, &[color([0, 255, 0]), number(35, 0.5)]),
                    state(59, &[color([0, 0, 255]), font(255)]),
                    state(60, &[border(255), number(35, 0.)]),
                    keyframes(
                        &[block(&ink(160, 1.)), block(&ink(240, 0.5))],
                        400.,
                        "linear",
                        &[0],
                    ),
                ];
                if paired {
                    fields.push(sidebar::policy("width", 400., "linear"));
                }
                if mount {
                    let row = |v, a| {
                        let mut row = ink(v, a);
                        if paired {
                            row.push(px(1, 64.));
                        }
                        block(&row)
                    };
                    let mut capture = keyframes(&[row(0, 1.), row(80, 0.5)], 400., "linear", &[0]);
                    capture[0] = 66;
                    fields.push(capture);
                }
                card(width, fields)
            };
            p.apply(&doc(animated(64., true)), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let show = |t: &mut Tree, ms, w, v, alpha, mask| {
                let fields = vec![
                    color(if mask & 2 != 0 {
                        [0, 0, 255]
                    } else if mask & 1 != 0 {
                        [0, 255, 0]
                    } else {
                        [v, 0, 0]
                    }),
                    font(if mask & 2 != 0 { 255 } else { v }),
                    border(if mask & 4 != 0 { 255 } else { v }),
                    number(
                        35,
                        if mask & 4 != 0 {
                            0.
                        } else if mask & 1 != 0 {
                            0.5
                        } else {
                            alpha
                        },
                    ),
                ];
                ordinary_pose(t, at(ms), doc(card(w, fields)), [96., 32.])
            };
            let first = show(&mut t, 0, 64., 0, 1., 0);
            let id = first.hits.target_at(first.viewport, 4., 4.).unwrap().0;
            present(&t, &first, start);
            select(&mut t, id, 1);
            let hover = show(&mut t, 100, 64., 20, 0.875, 1);
            select(&mut t, id, 3);
            drop(show(&mut t, 100, 64., 20, 0.875, 3));
            select(&mut t, id, 7);
            let invisible = show(&mut t, 200, 64., 40, 0.75, 7);
            // Withdrawal does not replace the mounted table or lose active states.
            p.apply(
                &set(1, 4, animated(if paired { 96. } else { 64. }, false)),
                1.,
            )
            .unwrap()
            .install_at(&mut t, at(200));
            drop(show(&mut t, 300, 64., 60, 0.625, 7));
            select(&mut t, id, 0);
            drop(show(&mut t, 300, 64., 60, 0.625, 0));
            select(&mut t, id, 3);
            drop(show(&mut t, 400, 64., 160, 1., 3));
            select(&mut t, id, 0);
            drop(show(&mut t, 500, 64., 160, 1., 0));
            select(&mut t, id, 1);
            let release = show(&mut t, 600, 64., 160, 1., 1);
            present(&t, &release, at(600));
            assert!(t.motion_active());
            let w = if paired { 80. } else { 64. };
            drop(show(&mut t, 800, w, 200, 0.75, 1));
            select(&mut t, id, 0);
            let reveal = show(&mut t, 800, w, 200, 0.75, 0);
            let pins = [first, hover, invisible, release, reveal];
            let saved = pins.each_ref().map(|s| s.rasterize().unwrap());
            t.sample_motion(at(900));
            t.refresh(96., 32., 1.).unwrap();
            assert!(pins.each_ref().map(|s| s.rasterize().unwrap()) == saved);
        }
    }
}

#[test]
fn a_state_can_cover_a_regular_material_during_an_installed_size_retarget() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for tag in [12, 15, 17, 52] {
        let material = |ms: u64| {
            let v = ms as u8;
            if tag == 52 {
                return materials::shadow(ms as f64 / 50., 2., [v, 0, 200, 120]);
            }
            let mut field = materials::gradient(&[[v, 0, 200, 255], [0, 200, v, 255]], ms as f64);
            field[0] = tag;
            if tag == 12 {
                field.insert(1, 0);
            }
            field
        };
        let cover = match tag {
            15 => border(220),
            17 => font(220),
            _ => color([0, 240, 40]),
        };
        for (headroom, group) in [(0, false), (80, false), (0, true), (80, true)] {
            let moving = |width, alpha| {
                let timing = if group {
                    sidebar::policies(&[("width", 100., "linear"), ("alpha", 100., "linear")])
                } else {
                    sidebar::policy("width", 100., "linear")
                };
                card(
                    width,
                    vec![
                        timing,
                        number(35, if group { alpha } else { 1. }),
                        state(46, std::slice::from_ref(&cover)),
                        state(59, &[number(35, 0.5)]),
                        state(60, &[number(35, 0.25)]),
                        keyframes(
                            &[block(&[material(0)]), block(&[material(200)])],
                            200.,
                            "linear",
                            &[0],
                        ),
                    ],
                )
            };
            let show = |t: &mut Tree, ms, width, alpha, mask: u8| {
                let ink = if mask & 1 == 0 {
                    vec![material(ms)]
                } else if tag == 52 {
                    vec![material(ms), cover.clone()]
                } else {
                    vec![cover.clone()]
                };
                let opacity = if mask & 4 != 0 {
                    0.25
                } else if mask & 2 != 0 {
                    0.5
                } else if group {
                    alpha
                } else {
                    1.
                };
                ordinary_pose(
                    t,
                    at(ms),
                    doc(card(width, [ink, vec![number(35, opacity)]].concat())),
                    [96., 32.],
                )
            };
            let (mut p, mut t) = (Publisher::new(headroom), Tree::for_session(headroom));
            p.apply(&doc(moving(40., 1.)), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let first = show(&mut t, 0, 40., 1., 0);
            let id = first.hits.target_at(first.viewport, 4., 4.).unwrap().0;
            present(&t, &first, start);
            select(&mut t, id, 1);
            p.apply(&set(1, 4, moving(72., 0.5)), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let over = show(&mut t, 0, 40., 1., 1);
            present(&t, &over, start);
            drop(over);
            select(&mut t, id, 3);
            let focus = show(&mut t, 25, 48., 0.875, 3);
            select(&mut t, id, 7);
            let down = show(&mut t, 50, 56., 0.75, 7);
            present(&t, &down, at(50));
            drop(show(&mut t, 75, 64., 0.625, 7));
            p.apply(&set(1, 4, moving(40., 1.)), 1.)
                .unwrap()
                .install_at(&mut t, at(100));
            let retarget = show(&mut t, 100, 56., 0.75, 7);
            present(&t, &retarget, at(100));
            select(&mut t, id, 0);
            let reveal = show(&mut t, 100, 56., 0.75, 0);
            let pins = [first, focus, down, retarget, reveal];
            let saved = pins.each_ref().map(|s| s.rasterize().unwrap());
            t.sample_motion(at(150));
            t.refresh(96., 32., 1.).unwrap();
            assert!(pins.each_ref().map(|s| s.rasterize().unwrap()) == saved);
            drop(pins);
            drop(show(&mut t, 150, 48., 0.875, 0));
            let end = show(&mut t, 200, 40., 1., 0);
            present(&t, &end, at(200));
            assert!(!t.motion_active());
        }
    }
}

#[test]
fn paired_compound_ink_keeps_its_opacity_group_and_inherited_brush_while_resizing() {
    let at = Instant::now();
    let row = |ms: u64, mask: u8| {
        let u = ms as f64 / 100.;
        let gradient = |tag| {
            let mut field =
                materials::gradient(&[[ms as u8, 0, 180, 255], [0, 160, ms as u8, 255]], 90. * u);
            field[0] = tag;
            if tag == 12 {
                field.insert(1, 0);
            }
            field
        };
        vec![
            if mask & 1 == 0 {
                gradient(12)
            } else {
                color([220, 0, 0])
            },
            if mask & 2 == 0 {
                gradient(17)
            } else {
                font(240)
            },
            if mask & 4 == 0 {
                border(ms as u8)
            } else {
                border(200)
            },
            materials::shadow(4. * u, 2., [0, 0, 0, 120]),
            number(31, 8. * u),
            number(35, 1. - 0.5 * u),
        ]
    };
    let run = keyframes(
        &[block(&row(0, 0)), block(&row(100, 0))],
        100.,
        "linear",
        &[0],
    );
    for (headroom, group) in [(0, false), (80, false), (0, true), (80, true)] {
        let moving = |width, y| {
            let policy = if group {
                sidebar::policies(&[("width", 50., "linear"), ("move_y", 100., "linear")])
            } else {
                sidebar::policy("width", 50., "linear")
            };
            card(
                width,
                vec![
                    run.clone(),
                    policy,
                    number(32, if group { y } else { 0. }),
                    state(46, &[color([220, 0, 0])]),
                    state(59, &[font(240)]),
                    state(60, &[border(200)]),
                ],
            )
        };
        let (mut p, mut t) = (Publisher::new(headroom), Tree::for_session(headroom));
        p.apply(&doc(moving(40., 0.)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        let authored = t.elements.attrs.authored(t.elements.ids[&1]);
        assert!(authored.motion_effect.font_material());
        assert!(authored.priced_group());
        let first = ordinary_pose(&mut t, at, doc(card(40., row(0, 0))), [96., 48.]);
        let id = first.hits.target_at(first.viewport, 4., 4.).unwrap().0;
        present(&t, &first, at);
        drop(first);
        p.apply(&set(1, 4, moving(72., 8.)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        let pins = [
            (0, 40., 0),
            (25, 56., 1),
            (50, 72., 3),
            (75, 72., 7),
            (100, 72., 0),
        ]
        .map(|(ms, w, mask)| {
            let time = at + Duration::from_millis(ms);
            if ms != 0 {
                select(&mut t, id, mask);
            }
            let mut fields = row(ms, mask);
            fields.push(number(32, if group { 8. * ms as f64 / 100. } else { 0. }));
            let s = ordinary_pose(&mut t, time, doc(card(w, fields)), [96., 48.]);
            present(&t, &s, time);
            let saved = s.rasterize().unwrap();
            (s, saved)
        });
        let conflict = card(
            72.,
            vec![
                run.clone(),
                number(35, 0.5),
                sidebar::policy("alpha", 100., "linear"),
                state(46, &[number(35, 1.)]),
            ],
        );
        assert!(p.apply(&set(1, 4, conflict.clone()), 1.).is_err());
        assert!(Tree::default().upload(&doc(conflict)).is_err());
        for (s, saved) in pins {
            assert!(s.rasterize().unwrap() == saved);
        }
    }
}

#[test]
fn hidden_change_alpha_retargets_from_its_installed_sample_not_the_override() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for headroom in [0, 80] {
        let (mut p, mut t) = (Publisher::new(headroom), Tree::for_session(headroom));
        let animated = |alpha| {
            card(
                64.,
                vec![
                    state(46, &[color([0, 255, 0]), number(35, 0.125)]),
                    number(35, alpha),
                    sidebar::policy("alpha", 400., "linear"),
                    keyframes(
                        &[block(&[color([0, 0, 0])]), block(&[color([240, 0, 0])])],
                        800.,
                        "linear",
                        &[0],
                    ),
                ],
            )
        };
        let show = |t: &mut Tree, ms, rgb, alpha| {
            ordinary_pose(
                t,
                at(ms),
                doc(card(64., vec![color(rgb), number(35, alpha)])),
                [96., 32.],
            )
        };
        p.apply(&doc(animated(1.)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let first = show(&mut t, 0, [0, 0, 0], 1.);
        present(&t, &first, start);
        let id = first.hits.target_at(first.viewport, 4., 4.).unwrap().0;
        select(&mut t, id, 1);
        p.apply(&set(1, 4, animated(0.)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let from = show(&mut t, 0, [0, 255, 0], 0.125);
        present(&t, &from, start);
        let half = show(&mut t, 200, [0, 255, 0], 0.125);
        present(&t, &half, at(200));
        drop(show(&mut t, 300, [0, 255, 0], 0.125));
        p.apply(&set(1, 4, animated(1.)), 1.)
            .unwrap()
            .install_at(&mut t, at(300));
        let retarget = show(&mut t, 300, [0, 255, 0], 0.125);
        present(&t, &retarget, at(300));
        assert!(!t.sample_motion(at(500)));
        select(&mut t, id, 0);
        drop(show(&mut t, 500, [150, 0, 0], 0.75));
    }
}

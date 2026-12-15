use super::*;

fn owner(target: Bytes, regular: bool, ms: f64) -> Bytes {
    let (width, animation) = if regular {
        (
            px(1, 40.),
            keyframes(
                &[block(&[px(1, 40.)]), block(&[target])],
                ms,
                "linear",
                &[0],
            ),
        )
    } else {
        (target, policy("width", ms, "linear"))
    };
    block(&[
        width,
        px(2, 20.),
        color([255, 0, 0]),
        vec![40, 1],
        animation,
    ])
}
fn triple() -> Bytes {
    [vec![1, 3], 3f64.to_be_bytes().to_vec()].concat()
}
fn show(t: &mut Tree, at: Instant, width: usize) -> paint::Scene {
    let s = frame(t, at);
    verify(&s, width);
    s.size_frame.observe(at);
    t.motion_endpoints().observe(at);
    s
}

#[test]
fn a_same_instant_weight_reversal_takes_its_own_interval_from_the_installed_share() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&row(owner(px(1, 40.), false, 1000.)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    show(&mut t, start, 40);
    let mut edit = |t: &mut Tree, ms, target, duration| {
        p.apply(&set(2, 4, owner(target, false, duration)), 1.)
            .unwrap()
            .install_at(t, at(ms))
    };
    edit(&mut t, 0, vec![1, 0], 1000.);
    show(&mut t, start, 40);
    let mid = show(&mut t, at(500), 170);
    edit(&mut t, 500, triple(), 1000.);
    let alternate = show(&mut t, at(500), 170);
    edit(&mut t, 500, vec![1, 0], 1000.);
    show(&mut t, at(500), 170);
    edit(&mut t, 500, vec![1, 0], 2000.);
    show(&mut t, at(1000), 235);
    assert!(t.motion_active());
    show(&mut t, at(1500), 300);
    assert!(!t.motion_active());
    verify(&mid, 170);
    verify(&alternate, 170);
}

#[test]
fn separately_installed_same_instant_regular_restarts_cannot_lend_their_origin() {
    for delay in [0, 250] {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let original = owner(vec![1, 0], true, 1000.);
        p.apply(&row(original.clone()), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let first = show(&mut t, start, 40);
        let key = first.hits.target_at(first.viewport, 5., 3.).unwrap().0;
        p.apply(&set(2, 4, owner(triple(), true, 1000.)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let alternate = show(&mut t, start, 40);
        p.apply(&set(2, 4, original), 1.)
            .unwrap()
            .install_at(&mut t, start);
        verify(&frame(&mut t, start), 40);
        drop(t.motion_endpoints());
        let last = show(&mut t, at(delay), 40);
        for s in [&first, &alternate, &last] {
            assert_eq!(s.hits.target_at(s.viewport, 5., 3.).unwrap().0, key);
        }
        show(&mut t, at(delay + 500), 170);
        show(&mut t, at(delay + 1000), 300);
        assert!(!t.motion_active());
    }
}

#[test]
fn an_older_terminal_claim_cannot_finish_the_replacement_on_the_same_occurrence() {
    #[derive(Clone, Copy)]
    enum Handoff {
        Lost,
        BeforeMeasure,
        AfterSeal,
    }
    use Handoff::*;
    for (regular, handoff) in [false, true]
        .into_iter()
        .flat_map(|regular| [Lost, BeforeMeasure, AfterSeal].map(|handoff| (regular, handoff)))
    {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let original = owner(vec![1, 0], regular, 1000.);
        let initial = if regular {
            original.clone()
        } else {
            owner(px(1, 40.), false, 1000.)
        };
        p.apply(&row(initial), 1.)
            .unwrap()
            .install_at(&mut t, start);
        show(&mut t, start, 40);
        if !regular {
            p.apply(&set(2, 4, original), 1.)
                .unwrap()
                .install_at(&mut t, start);
            show(&mut t, start, 40);
        }
        show(&mut t, at(500), 170);
        let claimed = frame(&mut t, at(1000));
        let endpoints = t.motion_endpoints();
        verify(&claimed, 300);
        p.apply(&set(2, 4, owner(triple(), regular, 1000.)), 1.)
            .unwrap()
            .install_at(&mut t, at(1000));
        // Only a delivered older claim can supply the last installed width
        // before Measure binds the next fill-change destination.
        let source = match (regular, handoff) {
            (true, _) => 40,
            (false, BeforeMeasure) => 300,
            (false, _) => 170,
        };
        let ready = matches!(handoff, AfterSeal).then(|| {
            let next = frame(&mut t, at(1000));
            verify(&next, source);
            (next, t.motion_endpoints())
        });
        if !matches!(handoff, Lost) {
            claimed.size_frame.observe(at(1100));
            endpoints.observe(at(1100));
        }
        if let Some((next, receipt)) = ready {
            assert!(t.motion_active());
            verify(&next, source);
            next.size_frame.observe(at(1200));
            receipt.observe(at(1200));
        } else {
            t.motion_active();
            show(&mut t, at(1200), source);
        }
        show(&mut t, at(1700), (source + 450) / 2);
        assert!(t.motion_active());
        show(&mut t, at(2200), 450);
        assert!(!t.motion_active());
        verify(&claimed, 300);
    }
}

#[test]
fn a_fill_change_can_join_at_the_old_deadline_or_leave_as_the_last_mover() {
    for (axis, kind, name) in [(1, 1, "width"), (2, 3, "height")] {
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        let (w, h) = xy(600., 20.);
        let cell = |rgb, fill, ms: Option<f64>| {
            let fields = [
                if fill { vec![axis, 0] } else { px(axis, 40.) },
                px(3 - axis, 20.),
                color(rgb),
                vec![40, 1],
            ];
            block(
                &fields
                    .into_iter()
                    .chain(ms.map(|v| policy(name, v, "linear")))
                    .collect::<Vec<_>>(),
            )
        };
        let red = [255, 0, 0];
        let blue = [0, 0, 255];
        for joining in [false, true] {
            let start = Instant::now();
            let at = |us| start + Duration::from_micros(us);
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            let mut apply =
                |t: &mut Tree, us, wire: Bytes| p.apply(&wire, 1.).unwrap().install_at(t, at(us));
            let show = |t: &mut Tree, us, a: f32, b: f32| {
                t.sample_motion(at(us));
                t.refresh(w, h, 1.).unwrap();
                let s = t.seal().unwrap();
                let pixels = s.rasterize().unwrap();
                for (id, origin, len, ink) in
                    [(2, 0., a, [255, 0, 0, 255]), (3, a, b, [0, 0, 255, 255])]
                {
                    let f = t.layers.frames[t.elements.ids[&id]];
                    assert!(
                        (xy(f.width, f.height).0 - len).abs() < 0.001,
                        "{us}: {f:?} vs {len}"
                    );
                    assert!((xy(f.x, f.y).0 - origin).abs() < 0.001);
                    for u in [2., len - 2.] {
                        let (x, y) = xy(origin + u, 3.);
                        let (_, hit, lx, ly) = s.hits.target_at(s.viewport, x, y).unwrap();
                        assert_eq!(hit, id);
                        assert!((xy(lx as f32, ly as f32).0 - u).abs() < 0.001);
                        let off = 4 * (y as usize * w as usize + x as usize);
                        assert_eq!(&pixels[off..off + 4], &ink);
                    }
                }
                s.size_frame.observe(at(us));
                s
            };
            let duration = if joining { 1000. } else { 2000. };
            apply(
                &mut t,
                0,
                upload(&[
                    node(
                        1,
                        kind,
                        block(&[px(axis, 600.), px(3 - axis, 20.)]),
                        &[2, 3],
                    ),
                    node(2, 4, cell(red, false, Some(1000.)), &[]),
                    node(3, 4, cell(blue, false, Some(duration)), &[]),
                ]),
            );
            show(&mut t, 0, 40., 40.);
            apply(&mut t, 0, set(2, 4, cell(red, true, Some(1000.))));
            if !joining {
                apply(&mut t, 0, set(3, 4, cell(blue, true, Some(duration))));
            }
            show(&mut t, 0, 40., 40.);
            if joining {
                let pin = show(&mut t, 999_999, 560., 40.);
                let old = pin.rasterize().unwrap();
                apply(
                    &mut t,
                    1_000_000,
                    set(3, 4, cell(blue, true, Some(duration))),
                );
                show(&mut t, 1_000_000, 560., 40.);
                show(&mut t, 1_500_000, 430., 170.);
                assert!(t.motion_active());
                show(&mut t, 2_000_000, 300., 300.);
                assert!(pin.rasterize().unwrap() == old);
            } else {
                show(&mut t, 1_000_000, 300., 170.);
                show(&mut t, 1_500_000, 300., 235.);
                assert!(t.motion_active());
                apply(&mut t, 1_500_000, set(3, 4, cell(blue, true, None)));
                show(&mut t, 1_500_000, 300., 300.);
            }
            assert!(!t.motion_active());
        }
    }
}

#[test]
fn two_independent_rows_commit_both_terminal_splits_or_neither() {
    let cell = |rgb, moving: bool| {
        let fields = [vec![1, 0], px(2, 12.), color(rgb), vec![40, 1]];
        let run = || {
            keyframes(
                &[block(&[px(1, 40.)]), block(&[vec![1, 0]])],
                1000.,
                "linear",
                &[0],
            )
        };
        block(
            &fields
                .into_iter()
                .chain(moving.then(run))
                .collect::<Vec<_>>(),
        )
    };
    let red = [255, 0, 0];
    let blue = [0, 0, 255];
    let lane = block(&[px(1, 300.), px(2, 12.)]);
    let doc = |moving| {
        upload(&[
            node(1, 1, block(&[px(1, 600.), px(2, 12.)]), &[2, 3]),
            node(2, 1, lane.clone(), &[4, 5]),
            node(3, 1, lane.clone(), &[6, 7]),
            node(4, 4, cell(red, moving), &[]),
            node(5, 4, cell(blue, false), &[]),
            node(6, 4, cell(red, moving), &[]),
            node(7, 4, cell(blue, false), &[]),
        ])
    };
    let mut plain = Raster::default();
    plain.tree.upload(&doc(false)).unwrap();
    plain.draw(600., 12., 1.).unwrap();
    for id in 4..=7 {
        assert_eq!(bounds(&plain, id).width, 150.);
    }
    for withdraw in [None, Some(4), Some(6)] {
        let start = Instant::now();
        let end = start + Duration::from_secs(1);
        let mut p = Publisher::new(0);
        let mut r = Raster::with_tree(Tree::for_session(0));
        p.apply(&doc(true), 1.)
            .unwrap()
            .install_at(&mut r.tree, start);
        r.draw(600., 12., 1.).unwrap();
        r.tree.motion_endpoints().observe(start);
        r.tree.sample_motion(start + Duration::from_millis(500));
        let old = r.draw(600., 12., 1.).unwrap().to_vec();
        let midpoint = |r: &Raster| {
            assert!(r.pixels() == old);
            for (x, id) in [(120., 5), (420., 7)] {
                assert_eq!(r.hit_at(x, 3.), Some((id, 25., 3.)));
            }
        };
        midpoint(&r);
        r.tree.sample_motion(end - Duration::from_micros(1));
        drop(r.prepare(600., 12., 1.).unwrap());
        r.tree.sample_motion(end);
        assert!(r.tree.layout(600., 12., f32::MAX).is_err());
        midpoint(&r);
        let error = r
            .prepare(600., 12., 1.)
            .unwrap()
            .submit(|candidate, reused| {
                assert!(!reused && candidate == plain.pixels());
                Err("refused joint delivery".into())
            })
            .unwrap_err();
        assert_eq!(error, "refused joint delivery");
        drop(r.tree.motion_endpoints());
        midpoint(&r);
        if let Some(id) = withdraw {
            // Each owner must still need its own terminal receipt, even if
            // its neighbor independently becomes an ordinary fill.
            p.apply(&set(id, 4, cell(red, false)), 1.)
                .unwrap()
                .install_at(&mut r.tree, end);
        }
        assert!(r.tree.motion_active());
        r.tree.sample_motion(end);
        assert!(r.draw(600., 12., 1.).unwrap() == plain.pixels());
        for (x, id) in [(120., 4), (420., 6)] {
            assert_eq!(r.hit_at(x, 3.), Some((id, 120., 3.)));
        }
        for id in 1..=7 {
            assert_eq!(bounds(&r, id), bounds(&plain, id));
        }
        assert!(r.tree.motion_active());
        r.tree.motion_endpoints().observe(end);
        assert!(!r.tree.motion_active());
        let draws = r.draws;
        r.draw(600., 12., 1.).unwrap();
        assert_eq!(r.draws, draws);
        assert!(r.tree.layers.trace.is_empty());
    }
}

#[test]
fn unmeasured_fill_edits_cannot_replace_the_running_interval_or_spend_the_retry_clock() {
    enum Edit {
        Coalesced,
        Reversed,
        Due,
        Reoffer,
        Retry,
        Cancel,
        First,
    }
    use Edit::*;
    for edit in [Coalesced, Reversed, Due, Reoffer, Retry, Cancel, First] {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let fixed = || owner(px(1, 40.), false, 2000.);
        p.apply(&row(fixed()), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let mut set_width = |t: &mut Tree, ms, attrs| {
            p.apply(&set(2, 4, attrs), 1.)
                .unwrap()
                .install_at(t, at(ms))
        };
        let first = show(&mut t, start, 40);
        let old = if matches!(edit, First) {
            first
        } else {
            set_width(&mut t, 0, owner(vec![1, 0], false, 2000.));
            show(&mut t, start, 40);
            show(&mut t, at(500), 105)
        };
        let before = if matches!(edit, First) { 40 } else { 105 };
        let pending = if matches!(edit, Cancel) {
            block(&[vec![1, 0], px(2, 20.), color([255, 0, 0]), vec![40, 1]])
        } else {
            owner(triple(), false, 1000.)
        };
        set_width(
            &mut t,
            if matches!(edit, Coalesced) { 750 } else { 500 },
            pending,
        );
        if !matches!(edit, Coalesced) {
            t.sample_motion(at(500));
            assert!(t.layout(600., 20., f32::MAX).is_err());
        }
        verify(&old, before);
        match edit {
            Coalesced | Reversed | Due => {
                let due = matches!(edit, Due);
                set_width(
                    &mut t,
                    if due { 2000 } else { 750 },
                    owner(vec![1, 0], false, 9000.),
                );
                if !due {
                    let s = frame(&mut t, at(750));
                    assert_eq!(t.layers.frames[t.elements.ids[&2]].width, 137.5);
                    for (x, id, local) in [(137., 2, 137.), (138., 3, 0.5)] {
                        let (_, hit, u, _) = s.hits.target_at(s.viewport, x, 3.).unwrap();
                        assert_eq!((hit, u), (id, local));
                    }
                    s.size_frame.observe(at(750));
                    show(&mut t, at(1000), 170);
                    assert!(t.motion_active());
                }
                show(&mut t, at(2000), 300);
            }
            Reoffer => {
                set_width(&mut t, 2000, owner(vec![1, 0], false, 2000.));
                // A different resolved destination is an edit even at the old deadline.
                p.apply(&set(1, 1, block(&[px(1, 800.), px(2, 20.)])), 1.)
                    .unwrap()
                    .install_at(&mut t, at(2000));
                for (ms, width) in [(2000, 105.), (3000, 252.5), (4000, 400.)] {
                    t.sample_motion(at(ms));
                    t.refresh(800., 20., 1.).unwrap();
                    let s = t.seal().unwrap();
                    assert_eq!(t.layers.frames[t.elements.ids[&2]].width, width);
                    assert_eq!(s.hits.target_at(s.viewport, width + 2., 3.).unwrap().1, 3);
                    s.size_frame.observe(at(ms));
                    assert_eq!(t.motion_active(), ms < 4000);
                }
            }
            Retry => {
                show(&mut t, at(750), 105);
                show(&mut t, at(1150), 243);
                assert!(t.motion_active());
                show(&mut t, at(1750), 450);
            }
            Cancel => {
                show(&mut t, at(750), 300);
                assert!(!t.elements.attrs.motion.has_tracks());
            }
            First => {
                set_width(&mut t, 750, fixed());
                show(&mut t, at(750), 40);
            }
        }
        assert!(!t.motion_active());
        assert!(!t.sample_motion(at(12000)));
        verify(&old, before);
    }
}

#[test]
fn a_regular_reversal_and_a_same_name_remount_have_distinct_attachment_histories() {
    #[derive(Debug, Clone, Copy)]
    enum Detour {
        Unchanged,
        Refused,
        Unmeasured,
        Failed,
        Dropped,
        Displayed,
        Remount,
    }
    use Detour::*;
    let trace = |full: bool, path: Detour| {
        let update = |attrs| {
            if full {
                at(row(attrs), 1)
            } else {
                set(2, 4, attrs)
            }
        };
        let start = Instant::now();
        let ms = |n| start + Duration::from_millis(n);
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let original = || owner(vec![1, 0], true, 1000.);
        p.apply(&row(original()), 1.)
            .unwrap()
            .install_at(&mut t, start);
        show(&mut t, start, 40);
        let old = show(&mut t, ms(500), 170);
        let tag = |s: &paint::Scene| s.hits.target_at(s.viewport, 5., 3.).unwrap().0;
        match path {
            Unchanged => (),
            Refused => assert!(p.apply(&update(owner(triple(), true, 0.)), 1.).is_err()),
            Remount => p
                .apply(&order(1, 1, &[3]), 1.)
                .unwrap()
                .install_at(&mut t, ms(500)),
            Unmeasured | Failed | Dropped | Displayed => {
                p.apply(&update(owner(triple(), true, 1000.)), 1.)
                    .unwrap()
                    .install_at(&mut t, ms(500));
                match path {
                    Unmeasured => (),
                    Failed => {
                        t.sample_motion(ms(500));
                        assert!(t.layout(600., 20., f32::MAX).is_err());
                    }
                    Dropped => {
                        verify(&frame(&mut t, ms(500)), 40);
                        drop(t.motion_endpoints());
                    }
                    _ => {
                        show(&mut t, ms(500), 40);
                        show(&mut t, ms(700), 122);
                    }
                }
            }
        }
        let wire = if matches!(path, Remount) && !full {
            patch(1, 1, &[edges(1, 1, &[2, 3]), node(2, 4, original(), &[])])
        } else {
            update(original())
        };
        p.apply(&wire, 1.).unwrap().install_at(&mut t, ms(750));
        let s = frame(&mut t, ms(750));
        assert_eq!(tag(&old) != tag(&s), matches!(path, Remount));
        let width = |t: &Tree| t.layers.frames[t.elements.ids[&2]].width;
        let first = width(&t);
        verify(&s, first as usize);
        s.size_frame.observe(ms(750));
        t.motion_endpoints().observe(ms(750));
        assert!(t.motion_active());
        let one = frame(&mut t, ms(1000));
        let second = width(&t);
        verify(&one, second as usize);
        one.size_frame.observe(ms(1000));
        t.motion_endpoints().observe(ms(1000));
        let active = t.motion_active();
        show(&mut t, ms(1750), 300);
        assert!(!t.motion_active());
        verify(&old, 170);
        (first, second, active)
    };
    for path in [
        Unchanged, Refused, Unmeasured, Failed, Dropped, Displayed, Remount,
    ] {
        let sparse = trace(false, path);
        assert_eq!(trace(true, path), sparse, "{path:?}");
        match path {
            Unchanged | Refused | Unmeasured | Failed | Dropped => {
                assert_eq!(sparse, (235., 300., false), "{path:?}")
            }
            Displayed | Remount => assert_eq!(sparse, (40., 105., true)),
        }
    }
}

#[test]
fn a_regular_reversal_refits_the_offer_but_cannot_recover_a_withdrawn_clock() {
    for withdraw in [false, true] {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let original = || owner(vec![1, 0], true, 1000.);
        p.apply(&row(original()), 1.)
            .unwrap()
            .install_at(&mut t, start);
        show(&mut t, start, 40);
        let old = show(&mut t, at(500), 170);
        let mut apply = |id, kind, attrs| {
            p.apply(&set(id, kind, attrs), 1.)
                .unwrap()
                .install_at(&mut t, at(750))
        };
        apply(2, 4, owner(triple(), true, 1000.));
        if withdraw {
            apply(2, 4, block(&[px(1, 40.), px(2, 20.)]));
        }
        apply(1, 1, block(&[px(1, 800.), px(2, 20.)]));
        apply(2, 4, original());
        for (ms, width) in [
            (750, if withdraw { 40. } else { 310. }),
            (1000, if withdraw { 130. } else { 400. }),
            (1750, 400.),
        ] {
            t.sample_motion(at(ms));
            t.refresh(800., 20., 1.).unwrap();
            let s = t.seal().unwrap();
            verify(&s, width as usize);
            assert_eq!(t.layers.frames[t.elements.ids[&2]].width, width);
            t.motion_endpoints().observe(at(ms));
            assert_eq!(t.motion_active(), ms < if withdraw { 1750 } else { 1000 });
        }
        verify(&old, 170);
    }
}

#[test]
fn a_refused_edit_at_motion_or_release_leaves_the_displayed_split_until_retry() {
    use super::super::disjoint::ordinary_pose;
    for full in [false, true] {
        for (when, replace, samples) in [
            (250, true, [(400, 40.), (900, 245.), (1400, 450.)]),
            (750, false, [(750, 235.), (1000, 300.), (1400, 300.)]),
            (1000, false, [(1000, 300.), (1200, 300.), (1400, 300.)]),
        ] {
            let start = Instant::now();
            let ms = |n| start + Duration::from_millis(n);
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&row(owner(vec![1, 0], true, 1000.)), 1.)
                .unwrap()
                .install_at(&mut t, start);
            show(&mut t, start, 40);
            let (before, installed) = if replace { (250, 105) } else { (500, 170) };
            let old = show(&mut t, ms(before), installed);
            let goal = if replace { triple() } else { vec![1, 0] };
            let alpha = if replace { 1. } else { 0.25 };
            let card = |w, animation: Option<Bytes>| {
                block(
                    &[
                        px(1, w),
                        px(2, 20.),
                        color([255, 0, 0]),
                        vec![40, 1],
                        number(35, alpha),
                    ]
                    .into_iter()
                    .chain(animation)
                    .collect::<Vec<_>>(),
                )
            };
            let animated = card(
                40.,
                Some(keyframes(
                    &[block(&[px(1, 40.)]), block(&[goal])],
                    1000.,
                    "linear",
                    &[0],
                )),
            );
            let edit = if full {
                at(row(animated), 1)
            } else {
                set(2, 4, animated)
            };
            p.apply(&edit, 1.).unwrap().install_at(&mut t, ms(when));
            t.sample_motion(ms(when));
            assert!(t.layout(600., 20., f32::MAX).is_err());
            let draw =
                |t: &mut Tree, time, w| ordinary_pose(t, ms(time), row(card(w, None)), [600., 20.]);
            drop(draw(&mut t, when, samples[0].1));
            drop(t.motion_endpoints());
            assert!(t.motion_active());
            verify(&old, installed);
            let deadline = if replace { 1400 } else { 1000 };
            for (time, w) in samples {
                let s = draw(&mut t, time, w);
                s.size_frame.observe(ms(time));
                t.motion_endpoints().observe(ms(time));
                assert_eq!(t.motion_active(), time < deadline);
            }
            verify(&old, installed);
        }
    }
}

#[test]
fn equal_red_endpoints_do_not_prove_the_same_blue_reservation_on_retry() {
    use super::super::disjoint::ordinary_pose;
    for regular in [true, false] {
        for (resize, reorder) in [(false, false), (true, false), (true, true)] {
            let start = Instant::now();
            let ms = |n| start + Duration::from_millis(n);
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            let doc = |resized, alpha, width: Option<f64>| {
                let mut a = width.map_or_else(
                    || owner(triple(), regular, 1000.),
                    |w| block(&[px(1, w), px(2, 20.), color([255, 0, 0]), vec![40, 1]]),
                );
                a[1] += 1;
                a.extend(number(35, alpha));
                upload(&[
                    node(
                        1,
                        1,
                        block(&[px(1, if resized { 750. } else { 600. }), px(2, 20.)]),
                        &[2, 3],
                    ),
                    node(2, 4, a, &[]),
                    node(
                        3,
                        4,
                        block(&[
                            if resized {
                                [vec![1], number(3, 2.)].concat()
                            } else {
                                vec![1, 0]
                            },
                            px(2, 20.),
                            color([0, 0, 255]),
                            vec![40, 1],
                        ]),
                        &[],
                    ),
                ])
            };
            if !regular {
                p.apply(&row(owner(px(1, 40.), false, 1000.)), 1.)
                    .unwrap()
                    .install_at(&mut t, start);
                show(&mut t, start, 40);
            }
            let initial = doc(false, 1., None);
            let initial = if regular { initial } else { at(initial, 1) };
            p.apply(&initial, 1.).unwrap().install_at(&mut t, start);
            let present = |t: &Tree, s: &paint::Scene, time| {
                s.size_frame.observe(ms(time));
                t.motion_endpoints().observe(ms(time));
            };
            let draw = |t: &mut Tree, time, w, resized, alpha| {
                ordinary_pose(t, ms(time), doc(resized, alpha, Some(w)), [750., 20.])
            };
            let first = draw(&mut t, 0, 40., false, 1.);
            present(&t, &first, 0);
            drop(first);
            let pin = draw(&mut t, 500, 245., false, 1.);
            present(&t, &pin, 500);
            let old = pin.rasterize().unwrap();
            if reorder {
                p.apply(&order(1, 1, &[3, 2]), 1.)
                    .unwrap()
                    .install_at(&mut t, ms(1000));

                let before = t.encode();
                assert!(p.apply(&order(1, 1, &[2, 3, 2]), 1.).is_err());
                assert!(t.encode() == before);
            }
            let accepted = doc(resize, 0.5, None);
            p.apply(&at(accepted.clone(), 1), 1.)
                .unwrap()
                .install_at(&mut t, ms(1000));
            t.sample_motion(ms(1000));
            assert!(t.layout(750., 20., f32::MAX).is_err());
            assert!(t.encode() == accepted);
            let lost = draw(&mut t, 1000, 450., resize, 0.5);
            drop(t.motion_endpoints());
            assert!(t.motion_active());
            let end = draw(&mut t, 1000, 450., resize, 0.5);
            let far = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, 700., 2.)
                    .map(|(_, id, x, y)| (id, x, y))
            };
            assert_eq!(far(&end), resize.then_some((3, 250., 2.)));
            assert_eq!(far(&pin), None);
            assert!(end.rasterize().unwrap() == lost.rasterize().unwrap());
            present(&t, &end, 1000);
            assert!(!t.motion_active());
            drop(lost);
            drop(end);
            drop(draw(&mut t, 1200, 450., resize, 0.5));
            assert!(!t.motion_active());
            assert!(old == pin.rasterize().unwrap());
        }
    }
}

#[test]
fn a_refused_content_pool_cannot_displace_the_fixed_change_at_release() {
    let start = Instant::now();
    let at = |us| start + Duration::from_micros(us);
    for (axis, kind, field, reason) in [
        (
            1,
            1,
            "width",
            "fill-width change requires a fixed-width or viewport-root fill Row with unrotated pixel or fill peers",
        ),
        (
            2,
            3,
            "height",
            "fill-height change requires a fixed-height or viewport-root fill Column with independent pixel or fill peers",
        ),
    ] {
        let dim = |w, h| if axis == 1 { (w, h) } else { (h, w) };
        let parent = |size| block(&[size, vec![3 - axis, 0]]);
        let target = |n| {
            block(&[
                [vec![axis], number(3, n)].concat(),
                vec![3 - axis, 0],
                vec![40, 1],
                color([255, 0, 0]),
                policy(field, 1000., "linear"),
            ])
        };
        let doc = |size| {
            upload(&[
                node(1, kind, parent(size), &[2, 3]),
                node(2, 4, target(1.), &[]),
                node(
                    3,
                    4,
                    block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                    &[],
                ),
            ])
        };
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        assert_eq!(p.apply(&doc(vec![axis, 1]), 1.).err().unwrap(), reason);
        p.apply(&doc(px(axis, 600.)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let show = |t: &mut Tree, us, viewport, red: f32| {
            let (w, h) = dim(viewport, 100.);
            t.sample_motion(at(us));
            t.refresh(w, h, 1.).unwrap();
            let s = t.seal().unwrap();
            for (id, width) in [(2, red), (3, 600. - red)] {
                let a = t.layers.frames[t.elements.ids[&id]];
                assert!((dim(a.width, a.height).0 - width).abs() < 0.001);
            }
            for (x, id) in [(red - 0.5, 2), (red + 0.5, 3)] {
                let (x, y) = dim(x, 1.);
                assert_eq!(s.hits.target_at(s.viewport, x, y).unwrap().1, id);
            }
            s.size_frame.observe(at(us));
            t.motion_endpoints().observe(at(us));
            s
        };
        show(&mut t, 0, 600., 300.);
        p.apply(&set(2, 4, target(3.)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        show(&mut t, 0, 600., 300.);
        let mid = show(&mut t, 500000, 600., 375.);
        let old = mid.rasterize().unwrap();
        show(&mut t, 999999, 600., 449.99985);
        let before = t.encode();
        assert_eq!(
            p.apply(&set(1, kind, parent(vec![axis, 1])), 1.)
                .err()
                .unwrap(),
            reason
        );
        assert_eq!(t.encode(), before);
        let end = show(&mut t, 1000000, 800., 450.);
        assert!(!t.motion_active());
        let (x, y) = dim(700., 1.);
        assert!(end.hits.target_at(end.viewport, x, y).is_none());
        assert_eq!(
            end.rasterize().unwrap(),
            show(&mut t, 2000000, 800., 450.).rasterize().unwrap()
        );
        assert_eq!(old, mid.rasterize().unwrap());
    }
}

#[test]
fn viewport_changes_reprice_without_a_new_clock_and_release_at_the_resized_split() {
    let start = Instant::now();
    let at = |us| start + Duration::from_micros(us);
    for (axis, kind, field) in [(1, 1, "width"), (2, 3, "height")] {
        let dim = |w, h| if axis == 1 { (w, h) } else { (h, w) };
        let fill = || block(&[vec![1, 0], vec![2, 0]]);
        let target = |n, paired: bool| {
            block(
                &[
                    [vec![axis], number(3, n)].concat(),
                    vec![3 - axis, 0],
                    vec![40, 1],
                    color([255, 0, 0]),
                    policy(field, 1000., "linear"),
                ]
                .into_iter()
                .chain(paired.then(|| scalar_spec(35, &[1., 0.5], 2000., "linear", &[0])))
                .collect::<Vec<_>>(),
            )
        };
        let peer = || block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]);
        let doc = |paired, nested: bool| {
            upload(
                &nested
                    .then(|| node(4, 4, fill(), &[1]))
                    .into_iter()
                    .chain([
                        node(1, kind, fill(), &[2, 3]),
                        node(2, 4, target(1., paired), &[]),
                        node(3, 4, peer(), &[]),
                    ])
                    .collect::<Vec<_>>(),
            )
        };
        let frame = |t: &mut Tree, us, viewport: f32, scale: f32, red: f32, install: bool| {
            let (w, h) = dim(viewport, 100.);
            let now = at(us);
            t.sample_motion(now);
            t.refresh(w, h, scale).unwrap();
            let s = t.seal().unwrap();
            for (id, width) in [(2, red), (3, viewport - red)] {
                let a = t.layers.frames[t.elements.ids[&id]];
                assert!(
                    (dim(a.width, a.height).0 - width).abs() < 0.001,
                    "{field} {us} @ {viewport}/{scale}: {a:?} expected {width}"
                );
            }
            for (edge, id) in [(red - 0.5, 2), (red + 0.5, 3)] {
                let (x, y) = dim(edge, 1.);
                let (_, pick, lx, ly) = s.hits.target_at(s.viewport, x, y).unwrap();
                assert_eq!(pick, id);
                if id == 3 {
                    assert!(
                        ((if axis == 1 { lx } else { ly }) - 0.5 / f64::from(scale)).abs() < 0.001,
                        "{field} {us} @ {viewport}/{scale}: {lx} {ly}"
                    );
                }
            }
            assert!(!t.elements.attrs.motion.ticking(t.elements.ids[&3]));
            if install {
                s.size_frame.observe(now);
                t.motion_endpoints().observe(now);
            }
            s
        };
        let begin = |paired| {
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            assert_eq!(
                p.apply(&doc(paired, true), 1.).err().unwrap(),
                "a viewport fill change requires a root Row or Column"
            );
            p.apply(&doc(paired, false), 1.)
                .unwrap()
                .install_at(&mut t, start);
            frame(&mut t, 0, 600., 1., 300., true);
            p.apply(&set(2, 4, target(3., paired)), 1.)
                .unwrap()
                .install_at(&mut t, start);
            (p, t)
        };
        for scale in [0.5, 1., 2.] {
            let (_p, mut t) = begin(false);
            frame(&mut t, 0, 600., 1., 300., true);
            let mid = frame(&mut t, 500_000, 600., 1., 375., true);
            let pin = mid.rasterize().unwrap();
            frame(&mut t, 999_999, 600., 1., 449.99985, true);
            let lost = frame(&mut t, 1_000_000, 800., scale, 600., false);
            assert!(t.motion_active());
            let end = frame(&mut t, 1_000_000, 800., scale, 600., true);
            assert!(lost.rasterize().unwrap() == end.rasterize().unwrap());
            assert!(!t.motion_active());
            let ink = end.rasterize().unwrap();
            for (x, rgb) in [(599, [255, 0, 0, 255]), (600, [0, 0, 255, 255])] {
                let index = 4 * if axis == 1 { x } else { 100 * x };
                assert_eq!(ink[index..index + 4], rgb);
            }
            drop(lost);
            frame(&mut t, 1_100_000, 640., 1., 480., true);
            assert!(!t.motion_active());
            assert!(pin == mid.rasterize().unwrap());
        }
        for paired in [false, true] {
            let (mut p, mut t) = begin(paired);
            // Lost first pose: a resize does not start the pending clock.
            frame(&mut t, 0, 600., 1., 300., false);
            frame(&mut t, 200_000, 800., 1., 300., true);
            // Resizing back onto the exact source does not finish it either.
            frame(&mut t, 450_000, 400., 1., 300., true);
            assert!(t.motion_active());
            p.apply(&set(3, 4, peer()), 1.)
                .unwrap()
                .install_at(&mut t, at(700_000));
            frame(&mut t, 700_000, 600., 1., 375., true);
            frame(&mut t, 950_000, 800., 1., 525., false);
            // An authored retarget with another resize uses installed 375,
            // not dropped 525 or the old run's current phase.
            p.apply(&set(2, 4, target(1., paired)), 1.)
                .unwrap()
                .install_at(&mut t, at(950_000));
            frame(&mut t, 950_000, 1000., 1., 375., true);
            frame(&mut t, 1_450_000, 1000., 1., 437.5, true);
            frame(&mut t, 1_950_000, 800., 1., 400., true);
            assert_eq!(t.motion_active(), paired);
            frame(&mut t, 2_000_000, 900., 1., 450., true);
            assert!(!t.motion_active());
        }
    }
}

#[test]
fn a_sparse_pixel_to_fill_change_cannot_borrow_the_viewport_through_a_wrapper() {
    for (axis, kind, field) in [(1, 1, "width"), (2, 3, "height")] {
        let fill = || block(&[vec![1, 0], vec![2, 0]]);
        let a = |n| block(&[n, vec![3 - axis, 0], policy(field, 1000., "linear")]);
        let doc = upload(&[
            node(4, 4, fill(), &[1]),
            node(1, kind, fill(), &[2, 3]),
            node(2, 4, a(px(axis, 40.)), &[]),
            node(3, 4, fill(), &[]),
        ]);
        let mut p = Publisher::new(0);
        p.apply(&doc, 1.).unwrap();
        assert_eq!(
            p.apply(&set(2, 4, a(vec![axis, 0])), 1.).err().unwrap(),
            "a viewport fill change requires a root Row or Column"
        );
    }
}

#[test]
fn exhausted_motion_generations_cannot_prepare_or_replace_a_live_run() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let first = || owner(vec![1, 0], true, 1000.);
    p.apply(&row(first()), 1.)
        .unwrap()
        .install_at(&mut t, start);
    show(&mut t, start, 40);
    p.set_test_generation(u64::MAX - 2);
    p.apply(&set(2, 4, owner(vec![1, 0], true, 2000.)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let early = frame(&mut t, start);
    let stale = t.motion_endpoints();
    assert_eq!(stale.edit_generation(), Some(u64::MAX - 1));
    early.size_frame.observe(start);
    stale.observe(start);
    let old = show(&mut t, at(500), 105);
    p.apply(&set(2, 4, owner(triple(), true, 1000.)), 1.)
        .unwrap()
        .install_at(&mut t, at(500));
    let pin = frame(&mut t, at(500));
    let last = t.motion_endpoints();
    assert_eq!(last.edit_generation(), Some(u64::MAX));
    assert_eq!(t.elements.topology, u64::MAX);
    for edit in [set(2, 4, first()), super::at(row(first()), 1)] {
        let result = p.apply(&edit, 1.);
        assert_eq!(
            result.err().as_deref(),
            Some("publication generation exhausted")
        );
        assert_eq!(t.elements.topology, u64::MAX);
        stale.observe(at(600));
        assert_eq!(t.motion_endpoints().edit_generation(), Some(u64::MAX));
        verify(&old, 105);
        verify(&pin, 40);
        assert!(t.motion_active());
    }
    pin.size_frame.observe(at(500));
    last.observe(at(500));
    assert_eq!(t.motion_endpoints().edit_generation(), None);
    show(&mut t, at(1000), 245);
    show(&mut t, at(1500), 450);
    assert!(!t.motion_active());
    verify(&old, 105);
    verify(&pin, 40);
}

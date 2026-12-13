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

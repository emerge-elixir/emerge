use super::*;

fn card(w: f64, alpha: f64, x: f64, policies: Vec<Bytes>) -> Bytes {
    block(
        &[
            &[
                number(35, alpha),
                px(1, w),
                px(2, 12.),
                number(31, x),
                color([255, 0, 0]),
                vec![40, 1],
            ][..],
            &policies,
        ]
        .concat(),
    )
}
fn declaration(w: f64, alpha: f64, fields: &[&str], paint: bool, enter: bool) -> Bytes {
    let times = fields
        .iter()
        .map(|&name| {
            if name == "alpha" {
                (name, 800., "ease_in")
            } else {
                (name, 400., "linear")
            }
        })
        .collect::<Vec<_>>();
    let entrance = || {
        let mut b = keyframes(
            &[
                block(&[px(1, 10.), number(35, 0.125)]),
                block(&[px(1, 30.), number(35, 0.25)]),
            ],
            400.,
            "linear",
            &[0],
        );
        b[0] = 66;
        b
    };
    card(
        w,
        alpha,
        0.,
        [
            (!times.is_empty()).then(|| sidebar::policies(&times)),
            paint.then(|| scalar_spec(31, &[8., 24.], 1600., "linear", &[0])),
            enter.then(entrance),
        ]
        .into_iter()
        .flatten()
        .collect(),
    )
}
fn doc(card: Bytes) -> Bytes {
    upload(&[
        node(1, 1, block(&[px(1, 120.), px(2, 16.)]), &[2, 3]),
        node(2, 4, card, &[]),
        node(
            3,
            4,
            block(&[px(1, 3.), px(2, 12.), color([0, 255, 0]), vec![40, 1]]),
            &[],
        ),
    ])
}
fn show(t: &mut Tree, when: Instant, w: f64, alpha: f64, x: f64) -> paint::Scene {
    ordinary_pose(t, when, doc(card(w, alpha, x, vec![])), [120., 16.])
}
const BOTH: &[&str] = &["alpha", "width"];
#[test]
fn a_discarded_width_and_opacity_release_cannot_start_either_run() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for paint in [false, true] {
        let x = |v| if paint { v } else { 0. };
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&doc(declaration(40., 0.8, BOTH, paint, true)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let first = show(&mut t, start, 10., 0.125, 0.);
        present(&t, &first, start);
        drop(first);
        // Same quantized alpha byte, different authored target: this IS an edit.
        p.apply(&set(2, 4, declaration(62., 0.8001, BOTH, paint, true)), 1.)
            .unwrap()
            .install_at(&mut t, at(200));
        drop(show(&mut t, at(200), 20., 0.1875, 0.));
        let old = show(&mut t, at(400), 30., 0.25, x(8.));
        let saved = old.rasterize().unwrap();
        let stale = t.motion_endpoints();
        p.apply(&set(2, 4, declaration(78., 0.8001, BOTH, paint, false)), 1.)
            .unwrap()
            .install_at(&mut t, at(600));
        stale.observe(at(650));
        assert!(t.motion_active());
        for (ms, w, phase, dx) in [
            (900, 30., 0_f64, 8.),
            (1100, 54., 0.25, 10.),
            (1300, 78., 0.5, 12.),
            (1700, 78., 1., 16.),
            (2500, 78., 1., 24.),
        ] {
            let s = show(
                &mut t,
                at(ms),
                w,
                0.25 + (0.8001 - 0.25) * phase.powi(3),
                x(dx),
            );
            present(&t, &s, at(ms));
            assert_eq!(t.motion_active(), ms < if paint { 2500 } else { 1700 });
        }
        assert!(saved == old.rasterize().unwrap());
    }
}
#[test]
fn withdrawing_a_pending_field_or_paint_does_not_replace_the_remaining_sources() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for (fields, keep_paint) in [
        (&["width"][..], false),
        (&["alpha"][..], false),
        (&["alpha"][..], true),
        (BOTH, false),
    ] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&doc(declaration(40., 1., BOTH, true, true)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let s = show(&mut t, start, 10., 0.125, 0.);
        present(&t, &s, start);
        drop(s);
        p.apply(&set(2, 4, declaration(78., 0.75, BOTH, true, true)), 1.)
            .unwrap()
            .install_at(&mut t, at(200));
        drop(show(&mut t, at(400), 30., 0.25, 8.));
        let stale = t.motion_endpoints();
        p.apply(
            &set(2, 4, declaration(78., 0.75, fields, keep_paint, true)),
            1.,
        )
        .unwrap()
        .install_at(&mut t, at(500));
        stale.observe(at(600));
        assert!(t.motion_active());
        for (ms, w, a, x) in [(900, 30., 0.25, 8.), (1100, 54., 0.2578125, 10.)] {
            let s = show(
                &mut t,
                at(ms),
                if fields.contains(&"width") { w } else { 78. },
                if fields.contains(&"alpha") { a } else { 0.75 },
                if keep_paint { x } else { 0. },
            );
            present(&t, &s, at(ms));
            assert!(t.motion_active());
        }
    }
}

#[test]
fn a_second_opacity_receipt_must_fit_before_an_entrance_retarget_is_accepted() {
    let full = doc(declaration(40., 1., &["width"], true, true));
    let measured = storage::Storage::default();
    let cap = {
        let mut p = Publisher::with_storage(0, measured.clone());
        let _cold = p.apply(&full, 1.).unwrap();
        measured.workspace.bytes().0
    };
    let mut p =
        Publisher::with_storage(0, storage::Storage::with_limits(1 << 20, 2 * cap, 1 << 20));
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&full, 1.).unwrap().install_at(&mut t, start);
    let pin = show(&mut t, start, 10., 0.125, 0.);
    present(&t, &pin, start);
    let saved = pin.rasterize().unwrap();
    assert_eq!(
        p.apply(&set(2, 4, declaration(78., 0.75, BOTH, true, true)), 1.)
            .err()
            .as_deref(),
        Some(storage::LIMIT)
    );
    assert!(t.encode() == full);
    p.apply(
        &set(2, 4, declaration(78., 1., &["width"], true, false)),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at(200));
    drop(show(&mut t, at(200), 20., 0.1875, 0.));
    let release = show(&mut t, at(400), 30., 1., 8.);
    present(&t, &release, at(400));
    drop(release);
    assert!(t.motion_active());
    drop(show(&mut t, at(600), 54., 1., 10.));
    assert!(saved == pin.rasterize().unwrap());
}

#[test]
fn unchanged_opacity_releases_to_its_target_and_can_retarget_without_restarting_width() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&doc(declaration(40., 0.625, BOTH, true, true)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let s = show(&mut t, start, 10., 0.125, 0.);
    present(&t, &s, start);
    drop(s);
    p.apply(&set(2, 4, declaration(78., 0.625, BOTH, true, true)), 1.)
        .unwrap()
        .install_at(&mut t, at(200));
    for (ms, w, a, x) in [
        (200, 20., 0.1875, 0.),
        (400, 30., 0.625, 8.),
        (600, 54., 0.625, 10.),
    ] {
        let s = show(&mut t, at(ms), w, a, x);
        present(&t, &s, at(ms));
        assert!(t.motion_active());
    }
    p.apply(&set(2, 4, declaration(78., 0.125, BOTH, true, false)), 1.)
        .unwrap()
        .install_at(&mut t, at(600));
    let s = show(&mut t, at(600), 54., 0.625, 10.);
    present(&t, &s, at(600));
    drop(s);
    drop(show(&mut t, at(800), 78., 0.6171875, 12.));
    drop(show(&mut t, at(1400), 78., 0.125, 18.));
}

#[test]
fn a_same_target_release_retry_starts_three_clocks_on_the_first_delivery() {
    for full in [false, true] {
        for delivered in [400, 650] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&doc(declaration(40., 0.625, BOTH, true, true)), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let first = show(&mut t, start, 10., 0.125, 0.);
            present(&t, &first, start);
            drop(first);
            let latest = || declaration(78., 0.75, BOTH, true, true);
            p.apply(&set(2, 4, latest()), 1.)
                .unwrap()
                .install_at(&mut t, at(200));
            let pinned = show(&mut t, at(200), 20., 0.1875, 0.);
            present(&t, &pinned, at(200));
            let saved = pinned.rasterize().unwrap();
            let same = if full {
                super::super::super::at(doc(latest()), 1)
            } else {
                set(2, 4, latest())
            };
            p.apply(&same, 1.).unwrap().install_at(&mut t, at(400));
            t.sample_motion(at(400));
            assert!(t.layout(120., 16., f32::MAX).is_err());
            assert!(t.motion_active());
            drop(show(&mut t, at(400), 30., 0.25, 8.));
            drop(t.motion_endpoints());
            assert!(t.motion_active());
            for (elapsed, w, a, x) in [
                (0, 30., 0.25, 8.),
                (200, 54., 0.2578125, 10.),
                (400, 78., 0.3125, 12.),
                (800, 78., 0.75, 16.),
                (1600, 78., 0.75, 24.),
            ] {
                let ts = at(delivered + elapsed);
                let s = show(&mut t, ts, w, a, x);
                present(&t, &s, ts);
                assert_eq!(t.motion_active(), elapsed < 1600);
            }
            assert_eq!(
                pinned.hits.target_at(pinned.viewport, 21., 3.).unwrap().1,
                3
            );
            assert!(saved == pinned.rasterize().unwrap());
        }
    }
}

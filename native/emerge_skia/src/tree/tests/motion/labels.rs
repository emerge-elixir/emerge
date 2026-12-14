use super::*;

fn owner(width: Bytes, policy: bool, ms: f64) -> Bytes {
    let fields = [width, px(2, 30.), color([255, 0, 0]), vec![40, 1]];
    block(
        &fields
            .into_iter()
            .chain(policy.then(|| sidebar::policy("width", ms, "linear")))
            .collect::<Vec<_>>(),
    )
}
fn label(a: Bytes, child: Bytes, root: bool) -> Bytes {
    label_with_host(4, a, child, root)
}
fn label_with_host(shape: u8, a: Bytes, child: Bytes, root: bool) -> Bytes {
    let mut nodes = vec![node(2, shape, a, &[4]), node(4, 5, child, &[])];
    if !root {
        nodes.insert(0, node(1, 1, block(&[px(1, 600.), px(2, 30.)]), &[2, 3]));
        nodes.push(node(
            3,
            4,
            block(&[vec![1, 0], px(2, 30.), vec![40, 1], color([0, 0, 255])]),
            &[],
        ));
    }
    upload(&nodes)
}
fn natural(word: &str, scale: f32) -> f32 {
    let mut t = Tree::default();
    t.upload(&label(owner(vec![1, 1], false, 0.), text(word), false))
        .unwrap();
    t.refresh(600., 60., scale).unwrap();
    t.layers.frames[t.elements.ids[&2]].width
}
fn verify(
    t: &mut Tree,
    at: Instant,
    scale: f32,
    width: f32,
    word: &str,
    root: bool,
) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(600., 60., scale).unwrap();
    assert!((t.layers.frames[t.elements.ids[&2]].width - width).abs() < 0.001);
    let s = t.seal().unwrap();
    let mut direct = Tree::default();
    // Static Column with the same allocation is an independent clipping host.
    direct
        .upload(&label_with_host(
            3,
            owner(px(1, f64::from(width) / f64::from(scale)), false, 0.),
            text(word),
            root,
        ))
        .unwrap();
    direct.refresh(600., 60., scale).unwrap();
    let compare = direct.seal().unwrap();
    assert_eq!(s.rasterize().unwrap(), compare.rasterize().unwrap());
    for i in 0..600 {
        let hit = |s: &paint::Scene| {
            s.hits
                .target_at(s.viewport, i as f32 + 0.5, 5.)
                .map(|(_, id, x, y)| (id, x, y))
        };
        assert_eq!(hit(&s), hit(&compare));
    }
    s
}
#[test]
fn text_only_growth_and_shrink_follow_natural_targets_in_the_row_and_at_root() {
    for root in [false, true] {
        for scale in [0.5, 1., 2.] {
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let a = natural("S", scale);
            let b = natural("Something", scale);
            assert!(a < b);
            p.apply(
                &label(owner(vec![1, 1], true, 1000.), text("S"), root),
                scale,
            )
            .unwrap()
            .install_at(&mut t, start);
            let pin = verify(&mut t, start, scale, a, "S", root);
            pin.size_frame.observe(start);
            assert!(!t.motion_active());
            for (ms, src, dst, word) in [(100, a, b, "Something"), (1200, b, a, "S")] {
                p.apply(&set(4, 5, text(word)), scale)
                    .unwrap()
                    .install_at(&mut t, at(ms));
                for dt in [0, 250, 500, 750, 1000] {
                    let w = src + (dst - src) * dt as f32 / 1000.;
                    verify(&mut t, at(ms + dt), scale, w, word, root)
                        .size_frame
                        .observe(at(ms + dt));
                }
                assert!(!t.motion_active());
            }
            assert_eq!(
                pin.rasterize().unwrap(),
                verify(&mut t, at(2500), scale, a, "S", root)
                    .rasterize()
                    .unwrap()
            );
        }
    }
}
#[test]
fn a_label_retargets_from_installed_ink_with_the_incoming_timing() {
    for retarget in [None, Some(600), Some(850)] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let update = |p: &mut Publisher, t: &mut Tree, w: Bytes, ms| {
            p.apply(&w, 1.).unwrap().install_at(t, at(ms))
        };
        let a = natural("S", 1.);
        let b = natural("Something", 1.);
        let c = natural("Something else", 1.);
        update(
            &mut p,
            &mut t,
            label(owner(vec![1, 1], true, 1000.), text("S"), false),
            0,
        );
        verify(&mut t, at(0), 1., a, "S", false)
            .size_frame
            .observe(at(0));
        t.motion_active();
        update(&mut p, &mut t, set(4, 5, text("Something")), 100);
        verify(&mut t, at(100), 1., a, "Something", false)
            .size_frame
            .observe(at(100));
        let mid = (a + b) / 2.;
        verify(&mut t, at(600), 1., mid, "Something", false)
            .size_frame
            .observe(at(600));
        let Some(ms) = retarget else {
            update(&mut p, &mut t, set(2, 4, owner(vec![1, 1], false, 0.)), 600);
            verify(&mut t, at(600), 1., b, "Something", false);
            assert!(!t.motion_active());
            continue;
        };
        if ms > 600 {
            drop(verify(
                &mut t,
                at(850),
                1.,
                a + (b - a) * 0.75,
                "Something",
                false,
            ));
        }
        update(
            &mut p,
            &mut t,
            set(2, 4, owner(vec![1, 1], true, 2000.)),
            ms,
        );
        update(&mut p, &mut t, set(4, 5, text("Something else")), ms);
        verify(&mut t, at(ms), 1., mid, "Something else", false)
            .size_frame
            .observe(at(ms));
        update(
            &mut p,
            &mut t,
            set(2, 4, owner(vec![1, 1], true, 50.)),
            ms + 50,
        );
        verify(
            &mut t,
            at(ms + 1000),
            1.,
            (mid + c) / 2.,
            "Something else",
            false,
        )
        .size_frame
        .observe(at(ms + 1000));
        verify(&mut t, at(ms + 2000), 1., c, "Something else", false)
            .size_frame
            .observe(at(ms + 2000));
        assert!(!t.motion_active());
    }
}

#[test]
fn a_label_rebases_its_presented_logical_width_on_display_scale_changes() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&label(owner(vec![1, 1], true, 1000.), text("S"), false), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let a = natural("S", 1.);
    let b = natural("Something", 2.);
    verify(&mut t, start, 1., a, "S", false)
        .size_frame
        .observe(start);
    t.motion_active();
    p.apply(&set(4, 5, text("Something")), 1.)
        .unwrap()
        .install_at(&mut t, at(100));
    assert!(t.layout(600., 60., 131072.).is_err());
    for (ms, w) in [(100, 2. * a), (600, (2. * a + b) / 2.), (1100, b)] {
        verify(&mut t, at(ms), 2., w, "Something", false)
            .size_frame
            .observe(at(ms));
    }
}
#[test]
fn content_clock_survives_equal_destinations_and_stops_on_policy_withdrawal() {
    let child = |w, s| block(&[px(1, w), text(s)[2..].to_vec()]);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let update = |p: &mut Publisher, t: &mut Tree, w: Bytes| p.apply(&w, 1.).unwrap().install(t);
    let width = |t: &mut Tree, ms| {
        let at = at(ms);
        t.sample_motion(at);
        t.refresh(600., 60., 1.).unwrap();
        t.seal().unwrap().size_frame.observe(at);
        t.layers.frames[t.elements.ids[&2]].width
    };
    update(
        &mut p,
        &mut t,
        label(owner(vec![1, 1], true, 1000.), child(40., "S"), false),
    );
    assert_eq!(width(&mut t, 0), 40.);
    assert!(!t.motion_active());
    update(&mut p, &mut t, set(4, 5, child(120., "S")));
    assert_eq!(width(&mut t, 100), 40.);
    update(&mut p, &mut t, set(2, 4, owner(vec![1, 1], true, 2000.)));
    update(&mut p, &mut t, set(4, 5, child(120., "T")));
    assert_eq!(width(&mut t, 600), 80.);
    assert_eq!(width(&mut t, 1100), 120.);
    assert!(!t.motion_active());
    update(&mut p, &mut t, set(4, 5, child(120., "S")));
    assert_eq!(width(&mut t, 1200), 120.);
    assert!(!t.motion_active());
    update(&mut p, &mut t, set(4, 5, child(40., "S")));
    assert_eq!(width(&mut t, 1250), 120.);
    assert_eq!(width(&mut t, 2250), 80.);
    update(&mut p, &mut t, set(2, 4, owner(vec![1, 1], false, 0.)));
    assert_eq!(width(&mut t, 2250), 40.);
    assert!(!t.motion_active());
}
#[test]
fn unsupported_label_sites_or_metric_sources_refuse_the_whole_transaction() {
    use super::super::attribute_table::{record, table};
    let a = owner(vec![1, 1], true, 100.);
    let good = label(a.clone(), text("S"), false);
    let mut d = Tree::default();
    d.upload(&good).unwrap();
    let saved = d.encode();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let at = Instant::now();
    p.apply(&good, 1.).unwrap().install_at(&mut t, at);
    let w = natural("S", 1.);
    let pin = verify(&mut t, at, 1., w, "S", false);
    pin.size_frame.observe(at);
    assert!(!t.motion_active());
    let bad_child = block(&[vec![1, 0], text("S")[2..].to_vec()]);
    for bad in [
        set(4, 5, bad_child.clone()),
        table(4, 4, &[(5, bad_child)], &[record(4, 0, 5, &[])]),
        table(
            1,
            1,
            &[(3, block(&[])), (4, a.clone()), (5, text("S"))],
            &[
                record(1, 0, 3, &[2]),
                record(2, 1, 4, &[4]),
                record(4, 2, 5, &[]),
            ],
        ),
        set(1, 1, block(&[number(78, 131072.)])),
        set(1, 1, block(&[state(46, &[number(50, 70000.)])])),
        set(2, 4, owner(px(1, 20.), true, 100.)),
        set(4, 5, block(&[number(49, -1.)])),
        super::super::at(
            upload(&[
                node(1, 1, block(&[]), &[2]),
                node(2, 4, a.clone(), &[4]),
                node(4, 4, block(&[]), &[]),
            ]),
            1,
        ),
    ] {
        assert!(p.apply(&bad, 1.).is_err());
        assert!(d.patch(&bad).is_err());
        assert_eq!(d.encode(), saved);
    }
    assert_eq!(
        pin.rasterize().unwrap(),
        verify(&mut t, at, 1., w, "S", false).rasterize().unwrap()
    );
}

#[test]
fn a_refused_layout_cannot_retarget_an_installed_text_run() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let a = natural("S", 1.);
    let b = natural("Something", 1.);
    p.apply(&label(owner(vec![1, 1], true, 1000.), text("S"), false), 1.)
        .unwrap()
        .install_at(&mut t, at(0));
    verify(&mut t, at(0), 1., a, "S", false)
        .size_frame
        .observe(at(0));
    p.apply(&set(4, 5, text("Something")), 1.)
        .unwrap()
        .install_at(&mut t, at(100));
    verify(&mut t, at(100), 1., a, "Something", false)
        .size_frame
        .observe(at(100));
    let pin = verify(&mut t, at(350), 1., a + 0.25 * (b - a), "Something", false);
    pin.size_frame.observe(at(350));
    let saved = pin.rasterize().unwrap();
    p.apply(&set(4, 5, text("Something else")), 1.)
        .unwrap()
        .install_at(&mut t, at(400));
    t.sample_motion(at(400));
    assert!(t.layout(600., 60., 131072.).is_err());
    p.apply(&set(4, 5, text("Something")), 1.)
        .unwrap()
        .install_at(&mut t, at(600));
    verify(&mut t, at(600), 1., (a + b) / 2., "Something", false)
        .size_frame
        .observe(at(600));
    verify(&mut t, at(1100), 1., b, "Something", false)
        .size_frame
        .observe(at(1100));
    assert!(!t.motion_active());
    assert_eq!(pin.rasterize().unwrap(), saved);
}
#[test]
fn installed_content_hits_cross_the_stationary_pointer_in_the_pinned_time_window() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let a = block(&[
        vec![1, 1],
        vec![2, 0],
        number(16, 20.),
        state(46, &[color([0, 0, 255])]),
        vec![40, 1],
        sidebar::policy("width", 1000., "linear"),
    ]);
    p.apply(&label(a, text("S"), false), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let target = |t: &mut Tree, ms| {
        let at = at(ms);
        t.sample_motion(at);
        t.refresh(600., 60., 1.).unwrap();
        let s = t.seal().unwrap();
        s.size_frame.observe(at);
        s.hits.target_at(s.viewport, 50., 20.).unwrap().1
    };
    assert_eq!(target(&mut t, 0), 3);
    p.apply(&set(4, 5, text("Something")), 1.)
        .unwrap()
        .install_at(&mut t, start);
    assert_eq!(target(&mut t, 0), 3);
    let first = (0..=1200)
        .step_by(50)
        .find(|&ms| target(&mut t, ms) == 2)
        .unwrap();
    assert!((200..=900).contains(&first));
}

#[test]
fn two_labels_follow_child_replacement_on_independent_clocks_in_one_row() {
    use super::super::attribute_table::{record, table};
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let defs = [
        (1, block(&[px(1, 600.), px(2, 30.)])),
        (4, owner(vec![1, 1], true, 1000.)),
        (4, owner(vec![1, 1], true, 2000.)),
        (5, text("S")),
        (4, block(&[vec![1, 0], vec![2, 0], vec![40, 1]])),
    ];
    let doc = table(
        0,
        1,
        &defs,
        &[
            record(1, 0, 1, &[2, 3, 7]),
            record(2, 1, 4, &[4]),
            record(3, 2, 4, &[5]),
            record(4, 3, 5, &[]),
            record(5, 3, 5, &[]),
            record(7, 4, 4, &[]),
        ],
    );
    p.apply(&doc, 1.).unwrap().install_at(&mut t, start);
    let pulse = |t: &mut Tree, ms| {
        let at = at(ms);
        t.sample_motion(at);
        t.refresh(600., 60., 1.).unwrap();
        let s = t.seal().unwrap();
        s.size_frame.observe(at);
        s
    };
    let pin = pulse(&mut t, 0);
    let saved = pin.rasterize().unwrap();
    assert!(!t.motion_active());
    // Replace the first leaf without editing its owner's attrs. Share the new
    // word across the two leaves; the siblings still have different clocks.
    let change = table(
        2,
        2,
        &[(4, defs[1].1.clone()), (5, text("Something"))],
        &[record(2, 0, 4, &[6]), record(6, 1, 5, &[])],
    );
    p.apply(&change, 1.).unwrap().install_at(&mut t, at(100));
    p.apply(
        &table(5, 5, &[(5, text("Something"))], &[record(5, 0, 5, &[])]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at(100));
    let a = natural("S", 1.);
    let b = natural("Something", 1.);
    for dt in [0, 500, 1000, 1500, 2000] {
        let s = pulse(&mut t, dt + 100);
        let widths = [1000., 2000.].map(|d| a + (b - a) * (dt as f32 / d).min(1.));
        for (id, w) in [2, 3].into_iter().zip(widths) {
            assert_eq!(t.layers.frames[t.elements.ids[&id]].width, w);
        }
        let x = widths[0] + widths[1];
        assert_eq!(t.layers.frames[t.elements.ids[&7]].x, x);
        assert_eq!(
            s.hits
                .target_at(s.viewport, x + 2., 2.)
                .map(|(_, id, x, _)| (id, x)),
            Some((7, 2.))
        );
    }
    assert!(!t.motion_active());
    assert_eq!(pin.rasterize().unwrap(), saved);
}

#[test]
fn binding_a_measured_width_preserves_the_installed_hover_ink() {
    use interaction::styles::{Inbox, Selection};
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let a = block(&[
        vec![1, 1],
        px(2, 30.),
        color([255, 0, 0]),
        state(46, &[color([0, 255, 0])]),
        sidebar::policy("width", 1000., "linear"),
    ]);
    p.apply(&label(a, text("Something else"), true), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let k = t.elements.ids[&2];
    let mut selection = Selection::default();
    selection
        .over
        .push(Attachment(k, t.elements.slots[k].attachment));
    let inbox = Inbox::default();
    inbox.post(&selection);
    assert!(inbox.collect(&mut t, false));
    let check = |t: &mut Tree| {
        t.refresh(240., 32., 1.).unwrap();
        let s = t.seal().unwrap();
        let pixels = s.rasterize().unwrap();
        assert_eq!(&pixels[4 * (240 * 28 + 1)..][..4], &[0, 255, 0, 255]);
        s
    };
    let first = check(&mut t);
    first.size_frame.observe(at);
    p.apply(&set(4, 5, text("S")), 1.)
        .unwrap()
        .install_at(&mut t, at);
    check(&mut t).size_frame.observe(at);
    t.sample_motion(at + Duration::from_millis(500));
    check(&mut t);
}

mod row;

#[test]
fn a_settled_natural_observer_needs_no_samples_or_layout_between_label_edits() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let a = natural("S", 1.);
    let b = natural("Something", 1.);
    p.apply(&label(owner(vec![1, 1], true, 1000.), text("S"), false), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let initial = verify(&mut t, start, 1., a, "S", false);
    initial.size_frame.observe(start);
    assert!(!t.motion_active());
    for (ms, src, dst, s) in [(100, a, b, "Something"), (1200, b, a, "S")] {
        p.apply(&set(4, 5, text(s)), 1.)
            .unwrap()
            .install_at(&mut t, at(ms));
        let first = verify(&mut t, at(ms), 1., src, s, false);
        first.size_frame.observe(at(ms));
        assert!(t.motion_active());
        let end = at(ms + 1000);
        let settled = verify(&mut t, end, 1., dst, s, false);
        settled.size_frame.observe(end);
        assert!(!t.motion_active());
        let shapes = t.layers.text.shapes;
        text::take_queries();
        for dt in [0, 16, 32, 99] {
            assert!(!t.sample_motion(end + Duration::from_millis(dt)));
            let mut work = LayoutWork::default();
            t.layout_with_work(600., 60., 1., Some(&mut work)).unwrap();
            assert!(work.reused_measure && work.reused_placement);
            assert!(t.layers.trace.is_empty());
            t.collect_output();
            let repeated = t.seal().unwrap();
            assert!(std::sync::Arc::ptr_eq(&settled.drawing, &repeated.drawing));
            assert_eq!(t.layers.text.shapes, shapes);
            assert_eq!(text::take_queries(), (0, 0));
            assert!(!t.motion_active());
        }
    }
}

#[test]
fn a_measured_content_detour_is_an_edit_but_its_discarded_drawing_starts_no_clock() {
    enum Detour {
        Coalesced,
        Refused,
        Reversed,
        Retried,
        Displayed,
    }
    use Detour::*;
    let (a, b, c) = (
        natural("S", 1.),
        natural("Something", 1.),
        natural("Something else", 1.),
    );
    let quarter = a + 0.25 * (b - a);
    for path in [Coalesced, Refused, Reversed, Retried, Displayed] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut apply =
            |t: &mut Tree, ms, wire: Bytes| p.apply(&wire, 1.).unwrap().install_at(t, at(ms));
        let show = |t: &mut Tree, ms, width, s| {
            let scene = verify(t, at(ms), 1., width, s, false);
            scene.size_frame.observe(at(ms));
            scene
        };
        apply(
            &mut t,
            0,
            label(owner(vec![1, 1], true, 1000.), text("S"), false),
        );
        show(&mut t, 0, a, "S");
        apply(&mut t, 100, set(4, 5, text("Something")));
        show(&mut t, 100, a, "Something");
        let old = show(&mut t, 350, quarter, "Something");
        let saved = old.rasterize().unwrap();
        apply(&mut t, 400, set(4, 5, text("Something else")));
        match path {
            Coalesced => (),
            Refused => {
                t.sample_motion(at(400));
                assert!(t.layout(600., 60., 131072.).is_err());
            }
            Reversed | Retried => drop(verify(
                &mut t,
                at(400),
                1.,
                quarter,
                "Something else",
                false,
            )),
            Displayed => {
                show(&mut t, 400, quarter, "Something else");
                show(&mut t, 600, quarter + 0.2 * (c - quarter), "Something else");
            }
        }
        if !matches!(path, Retried) {
            apply(&mut t, 600, set(4, 5, text("Something")));
        }
        if matches!(path, Coalesced | Refused) {
            // Neither path resolved a new target for the content observer.
            show(&mut t, 600, (a + b) / 2., "Something");
            show(&mut t, 1100, b, "Something");
        } else {
            let src = if matches!(path, Displayed) {
                quarter + 0.2 * (c - quarter)
            } else {
                quarter
            };
            let (goal, s) = if matches!(path, Retried) {
                (c, "Something else")
            } else {
                (b, "Something")
            };
            show(&mut t, 600, src, s);
            show(&mut t, 1100, (src + goal) / 2., s);
            assert!(t.motion_active());
            drop(verify(&mut t, at(1600), 1., goal, s, false));
            assert!(t.motion_active());
            show(&mut t, 1600, goal, s);
        }
        assert!(!t.motion_active());
        assert!(old.rasterize().unwrap() == saved);
        assert_eq!(
            old.hits
                .target_at(old.viewport, quarter + 1., 3.)
                .unwrap()
                .1,
            3
        );
    }
}

#[test]
fn a_content_retry_spends_only_the_interval_since_its_first_installation() {
    let (a, b) = (natural("S", 1.), natural("Something", 1.));
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&label(owner(vec![1, 1], true, 1000.), text("S"), false), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let old = verify(&mut t, start, 1., a, "S", false);
    old.size_frame.observe(start);
    let pixels = old.rasterize().unwrap();
    p.apply(&set(4, 5, text("Something")), 1.)
        .unwrap()
        .install_at(&mut t, at(100));
    t.sample_motion(at(100));
    assert!(t.layout(600., 60., 131072.).is_err());
    let admitted = verify(&mut t, at(100), 1., a, "Something", false)
        .size_frame
        .single_run();
    for (ms, phase, install) in [
        (150, 0., false),
        (200, 0., true),
        (250, 0.05, false),
        (300, 0.1, true),
        (1100, 0.9, true),
        (1200, 1., true),
    ] {
        let scene = verify(&mut t, at(ms), 1., a + phase * (b - a), "Something", false);
        assert!(admitted.ptr_eq(&scene.size_frame.single_run()));
        if install {
            scene.size_frame.observe(at(ms));
        }
        assert_eq!(t.motion_active(), ms < 1200);
        assert!(old.rasterize().unwrap() == pixels);
    }
}

#[test]
fn an_empty_publication_severs_the_label_source_before_its_last_reader_releases() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut apply =
        |t: &mut Tree, ms, wire: Bytes| p.apply(&wire, 1.).unwrap().install_at(t, at(ms));
    let doc = |s| label(owner(vec![1, 1], true, 1000.), text(s), false);
    let a = natural("S", 1.);
    let b = natural("Something", 1.);
    let c = natural("new", 1.);
    apply(&mut t, 0, doc("S"));
    verify(&mut t, start, 1., a, "S", false)
        .size_frame
        .observe(start);
    apply(&mut t, 100, set(4, 5, text("Something")));
    verify(&mut t, at(100), 1., a, "Something", false)
        .size_frame
        .observe(at(100));
    let old = verify(&mut t, at(600), 1., (a + b) / 2., "Something", false);
    old.size_frame.observe(at(600));
    let run = old.size_frame.single_run();
    let saved = old.rasterize().unwrap();
    let key = old.hits.target_at(old.viewport, 2., 3.).unwrap().0;
    apply(&mut t, 650, set(4, 5, text("pending target")));
    apply(&mut t, 650, patch(1, 0, &[]));
    t.sample_motion(at(650));
    t.refresh(600., 60., 1.).unwrap();
    let empty = t.seal().unwrap();
    empty.size_frame.observe(at(650));
    assert!(t.root.is_none() && !t.motion_active() && !t.elements.attrs.motion.has_tracks());
    assert!(empty.rasterize().unwrap().iter().all(|&v| v == 0));
    assert!(empty.hits.target_at(empty.viewport, 2., 3.).is_none());
    assert!(!empty.hits.has_target(key));
    apply(&mut t, 700, doc("new"));
    old.size_frame.observe(at(710));
    let fresh = verify(&mut t, at(720), 1., c, "new", false);
    assert!(!fresh.hits.has_target(key));
    fresh.size_frame.observe(at(720));
    assert!(!t.motion_active());
    assert!(old.hits.has_target(key));
    assert!(old.rasterize().unwrap() == saved);
    assert!(run.upgrade().is_some());
    drop(old);
    // Reuse any now-vacant receipt slot without tearing down the live session.
    apply(&mut t, 800, set(4, 5, text("S")));
    verify(&mut t, at(800), 1., c, "S", false)
        .size_frame
        .observe(at(800));
    assert!(run.upgrade().is_none());
    verify(&mut t, at(1300), 1., (c + a) / 2., "S", false)
        .size_frame
        .observe(at(1300));
    verify(&mut t, at(1800), 1., a, "S", false)
        .size_frame
        .observe(at(1800));
    assert!(!t.motion_active());
}

#[test]
fn a_scaled_move_keeps_the_first_shown_width_and_last_accepted_text() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let scale = 2.;
    let attrs = owner(vec![1, 1], true, 1000.);
    let row = block(&[px(1, 300.), px(2, 30.)]);
    let peer = |id| {
        node(
            id,
            4,
            block(&[vec![1, 0], px(2, 30.), vec![40, 1], color([0, 0, 255])]),
            &[],
        )
    };
    let doc = upload(&[
        node(1, 3, block(&[px(1, 300.), px(2, 60.)]), &[10, 20]),
        node(10, 1, row.clone(), &[2, 3]),
        node(2, 4, attrs.clone(), &[4]),
        node(4, 5, text("S"), &[]),
        peer(3),
        node(20, 1, row, &[5]),
        peer(5),
    ]);
    let present = |t: &mut Tree, ms| {
        t.sample_motion(at(ms));
        t.refresh(600., 120., scale).unwrap();
        let s = t.seal().unwrap();
        s.size_frame.observe(at(ms));
        s
    };
    p.apply(&doc, scale).unwrap().install_at(&mut t, start);
    let old = present(&mut t, 0);
    let saved = old.rasterize().unwrap();
    let pick = |s: &paint::Scene, x, y| s.hits.target_at(s.viewport, x, y).unwrap();
    let key = pick(&old, 2., 4.).0;
    let a = natural("S", scale);
    let final_text = "latest accepted";
    let b = natural(final_text, scale);
    let intermediate = natural("a longer label", scale);
    assert!(a < intermediate && intermediate != b && a < b);
    for word in ["a longer label", final_text] {
        p.apply(&set(4, 5, text(word)), scale)
            .unwrap()
            .install_at(&mut t, at(100));
    }
    let accepted = t.encode();
    assert!(p.apply(&set(4, 5, vec![255]), scale).is_err());
    assert_eq!(t.encode(), accepted);
    let reparent = patch(
        1,
        1,
        &[
            edges(1, 3, &[10, 20]),
            edges(10, 1, &[3]),
            edges(20, 1, &[2, 5]),
        ],
    );
    p.apply(&reparent, scale)
        .unwrap()
        .install_at(&mut t, at(100));
    for (ms, width) in [(100, a), (600, (a + b) / 2.), (1100, b), (1200, b)] {
        if ms == 600 || ms == 1200 {
            p.apply(&set(2, 4, attrs.clone()), scale)
                .unwrap()
                .install_at(&mut t, at(ms));
            p.apply(&set(4, 5, text(final_text)), scale)
                .unwrap()
                .install_at(&mut t, at(ms));
        }
        let s = present(&mut t, ms);
        if ms == 1200 {
            assert!(t.layers.trace.is_empty());
        }
        assert_eq!(pick(&s, 2., 64.).0, key);
        assert_eq!(pick(&s, 2., 4.).1, 3);
        assert_eq!(t.layers.frames[t.elements.ids[&3]].width, 600.);
        assert_eq!(t.layers.frames[t.elements.ids[&2]].width, width);
        let (_, id, x, y) = pick(&s, width + 2., 64.);
        assert_eq!((id, x, y), (5, 1., 2.));
        let mut plain = Tree::default();
        plain
            .upload(&label_with_host(
                3,
                owner(px(1, f64::from(width) / 2.), false, 0.),
                text(final_text),
                false,
            ))
            .unwrap();
        plain.refresh(600., 60., scale).unwrap();
        assert!(
            s.rasterize().unwrap()[600 * 60 * 4..] == plain.seal().unwrap().rasterize().unwrap()
        );
        assert_eq!(t.motion_active(), ms < 1100);
        assert_eq!(pick(&old, a + 2., 4.).1, 3);
        assert_eq!(pick(&old, 2., 64.).1, 5);
        assert!(old.rasterize().unwrap() == saved);
    }
}

#[test]
fn two_content_targets_cannot_displace_a_running_literal_box() {
    let pair = |size: Option<(f64, f64)>| {
        let (w, h) = size.map_or((vec![1, 1], vec![2, 1]), |(w, h)| (px(1, w), px(2, h)));
        block(&[
            w,
            h,
            color([255, 0, 0]),
            vec![40, 1],
            sidebar::policies(&[("width", 1000., "linear"), ("height", 1000., "linear")]),
        ])
    };
    let doc = |size| {
        upload(&[
            node(1, 1, block(&[px(1, 200.), px(2, 80.)]), &[2, 3]),
            node(2, 4, pair(size), &[4]),
            node(4, 4, block(&[px(1, 40.), px(2, 20.)]), &[]),
            node(
                3,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    let reason = Some("unsupported change policy: group size requires a literal pixel dimension");
    for scale in [0.5, 1., 2.] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        assert_eq!(p.apply(&doc(None), scale).err().as_deref(), reason);
        p.apply(&doc(Some((40., 20.))), scale)
            .unwrap()
            .install_at(&mut t, start);
        let draw = |t: &mut Tree, ts, w, h| {
            t.sample_motion(at(ts));
            t.refresh(200. * scale, 80. * scale, scale).unwrap();
            let s = t.seal().unwrap();
            let r = t.layers.frames[t.elements.ids[&2]];
            assert_eq!((r.width, r.height), (w * scale, h * scale));
            let data = s.rasterize().unwrap();
            for (x, y, id, rgba) in [
                (w - 2., h - 2., Some(2), [255, 0, 0, 255]),
                (w - 2., h + 2., None, [0; 4]),
                (w + 2., h - 2., Some(3), [0, 0, 255, 255]),
            ] {
                let (x, y) = (x * scale, y * scale);
                assert_eq!(s.hits.target_at(s.viewport, x, y).map(|p| p.1), id);
                assert_eq!(
                    data.as_chunks::<4>().0[(y * 200. * scale + x) as usize],
                    rgba
                );
            }
            s.size_frame.observe(at(ts));
            s
        };
        let pin = draw(&mut t, 0, 40., 20.);
        let old = pin.rasterize().unwrap();
        let end = Some((120., 60.));
        p.apply(&set(2, 4, pair(end)), scale)
            .unwrap()
            .install_at(&mut t, at(100));
        draw(&mut t, 100, 40., 20.);
        for wire in [set(2, 4, pair(None)), super::super::at(doc(None), 1)] {
            assert_eq!(p.apply(&wire, scale).err().as_deref(), reason);
            assert!(t.encode() == doc(end));
        }
        draw(&mut t, 600, 80., 40.);
        assert!(t.motion_active());
        draw(&mut t, 1100, 120., 60.);
        assert!(!t.motion_active());
        assert!(pin.rasterize().unwrap() == old);
    }
}

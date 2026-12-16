use super::*;

fn metrics(size: f64, letter: f64, word: f64) -> [Bytes; 3] {
    [number(16, size), number(49, letter), number(50, word)]
}
fn doc(parent: &[Bytes], fields: &[Bytes]) -> Bytes {
    upload(&[
        node(1, 4, block(parent), &[2]),
        node(2, 1, block(fields), &[3, 4]),
        node(3, 5, text("Hi a"), &[]),
        node(4, 4, block(&metrics(12., 0., 0.)), &[5]),
        node(5, 5, text("fixed x"), &[]),
    ])
}
fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(180., 64., 1.).unwrap();
    t.seal().unwrap()
}
fn reference(wire: &[u8]) -> Bytes {
    let mut t = Tree::default();
    t.upload(wire).unwrap();
    draw(&mut t, Instant::now()).rasterize().unwrap()
}
fn same(frame: &paint::Scene, expected: &[u8]) {
    let actual = frame.rasterize().unwrap();
    assert_eq!(actual.len(), expected.len());
    if let Some((i, (a, b))) = actual
        .chunks_exact(4)
        .zip(expected.chunks_exact(4))
        .enumerate()
        .find(|(_, (a, b))| a != b)
    {
        panic!("at ({},{}): {a:?} != {b:?}", i % 180, i / 180);
    }
}
fn table(rows: &[Bytes]) -> Bytes {
    exit(keyframes(rows, 100., "linear", &[0]))
}

#[test]
fn an_undisplayed_policy_uses_installed_local_or_inherited_samples_even_after_a_discarded_tick() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let key = |i: u8| {
        let u = f64::from(i);
        [
            number(16, 10. + 4. * u),
            number(49, 2. - u),
            number(50, 2. * u - 4.),
            vec![17, 0, 50 * i, 0, 200 - 50 * i],
        ]
    };
    for local in [true, false] {
        let mut t = Tree::for_session(80);
        let mut p = Publisher::new(80);
        let run = keyframes(&[block(&key(0)), block(&key(4))], 100., "linear", &[0]);
        let wire = if local {
            doc(&[], &[run, fade()])
        } else {
            doc(&[run], &[fade()])
        };
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        present_initial(&mut t, at, 180., 64., 1.);
        let shown = draw(&mut t, ms(50));
        let expected = |i| reference(&doc(&[], &key(i)));
        same(&shown, &expected(2));
        same(&draw(&mut t, ms(75)), &expected(3));
        let mut last = key(0);
        last.reverse();
        let policy = table(&[block(&key(4)), block(&last), block(&key(4))]);
        p.apply(&set(2, 1, block(&[number(16, 8.), policy])), 1.)
            .unwrap()
            .install_at(&mut t, ms(80));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(90));
        let first = draw(&mut t, ms(90));
        t.motion_endpoints().observe(ms(100));
        let mid = draw(&mut t, ms(125));
        let next = draw(&mut t, ms(150));
        let last = draw(&mut t, ms(200));
        for (frame, i) in [(&shown, 2), (&first, 2), (&mid, 1), (&next, 0), (&last, 4)] {
            same(frame, &expected(i));
        }
    }
}

#[test]
fn default_size_is_local_to_each_scaled_text_site_even_during_an_enclosing_cut() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let scene = |fields: &[Bytes], size: Option<f64>| {
        let label = |scale| {
            let raw = [text("Hi")[2..].to_vec(), number(78, scale)];
            // At 50% the default 16 at this site blends into 24 at the root.
            block(
                &raw.into_iter()
                    .chain(size.map(|u| number(16, 16. * (1. - u) + 24. * u / scale)))
                    .collect::<Vec<_>>(),
            )
        };
        upload(&[
            node(1, 4, block(&[]), &[2]),
            node(2, 4, block(&[fade()]), &[3]),
            node(3, 1, block(fields), &[4, 5]),
            node(4, 5, label(0.5), &[]),
            node(5, 5, label(2.), &[]),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let policy = exit(scalar_spec(16, &[40., 24.], 100., "linear", &[0]));
    p.apply(&scene(&[policy], None), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(3, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    let half = draw(&mut t, ms(50));
    let pixels = reference(&scene(&[], Some(0.5)));
    same(&half, &pixels);
    same(&draw(&mut t, ms(75)), &reference(&scene(&[], Some(0.75))));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, half.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(80));
    same(&draw(&mut t, ms(80)), &pixels);
    same(&half, &pixels);
}

#[test]
fn interaction_metrics_use_the_declaring_scale_and_interpolate_only_requested_fields() {
    use interaction::styles::{Inbox, Selection};
    let at = Instant::now();
    for (tag, end, midpoint) in [
        (16, 12., metrics(10., -1., 2.)),
        (49, -5., metrics(8., -3., 2.)),
        (50, -6., metrics(8., -1., -2.)),
    ] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let policy = exit(scalar_spec(tag, &[30., end], 100., "linear", &[0]));
        let wire = doc(
            &[state(46, &metrics(16., -2., 4.))],
            &[number(78, 2.), policy],
        );
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        drop(draw(&mut t, at));
        let k = t.elements.ids[&1];
        let mut s = Selection::default();
        s.over.push(Attachment(k, t.elements.slots[k].attachment));
        let inbox = Inbox::default();
        inbox.post(&s);
        inbox.collect(&mut t, false);
        let shown = draw(&mut t, at);
        let expected = |m: &[Bytes]| reference(&doc(&[], &[&[number(78, 2.)][..], m].concat()));
        same(&shown, &expected(&metrics(8., -1., 2.)));
        inbox.post(&Selection::default());
        inbox.collect(&mut t, false);
        drop(draw(&mut t, at));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, at);
        same(&draw(&mut t, at), &shown.rasterize().unwrap());
        t.motion_endpoints().observe(at);
        same(
            &draw(&mut t, at + Duration::from_millis(50)),
            &expected(&midpoint),
        );
    }
}

#[test]
fn wrapping_and_editor_rows_follow_the_sample_without_restoring_input() {
    check_text_sites(|step| metrics(10. + step * 2., step / 2., -step / 2.).into());
}

#[test]
fn layout_scale_exits_keep_editor_selections_and_move_sibling_hits() {
    check_text_sites(|step| vec![number(78, 1. - step / 8.)]);
}

fn check_text_sites(fields: impl Fn(f64) -> Vec<Bytes>) {
    let at = Instant::now();
    for headroom in [0, 80] {
        for shape in [5, 7, 10, 12] {
            let scene = |fields: &[Bytes]| {
                let txt = text("Hi hi hi")[2..].to_vec();
                let base = match shape {
                    5 => vec![txt],
                    7 => vec![px(1, 56.), vec![40, 1]],
                    _ => vec![px(1, 56.), px(2, 44.), txt],
                };
                let root = node(1, 3, block(&[px(1, 180.), px(2, 64.)]), &[2, 3]);
                let group = node(
                    2,
                    shape,
                    block(&[&base[..], fields].concat()),
                    if shape == 7 { &[4] } else { &[] },
                );
                let peer = node(
                    3,
                    4,
                    block(&[vec![1, 0], px(2, 4.), color([60, 0, 200]), vec![40, 1]]),
                    &[],
                );
                upload(
                    &[root, group, peer]
                        .into_iter()
                        .chain((shape == 7).then(|| node(4, 5, text("Hi hi hi"), &[])))
                        .collect::<Vec<_>>(),
                )
            };
            let mut p = Publisher::new(headroom);
            let mut t = Tree::for_session(headroom);
            let start = fields(0.);
            let end = fields(4.);
            let policy = table(&[block(&end), block(&end)]);
            let select = |t: &mut Tree| {
                let k = t.elements.ids[&2];
                let key = Attachment(k, t.elements.slots[k].attachment);
                let inbox = editor::Inbox::default();
                inbox.focus(Some(key));
                assert!(inbox.pick(key, &t.elements.editors[&k].input, editor::Pick::Word(1)));
                assert!(inbox.collect(t));
                assert!(!t.elements.editors[&k].selection.range().is_empty());
                key
            };
            let wire = scene(&[&start[..], &[policy]].concat());
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
            let selected = matches!(shape, 10 | 12).then(|| select(&mut t));
            let shown = draw(&mut t, at);
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            same(&draw(&mut t, at), &shown.rasterize().unwrap());
            t.motion_endpoints().observe(at);
            let frames = [25, 50, 75, 100].map(|m| draw(&mut t, at + Duration::from_millis(m)));
            for (i, s) in frames.iter().enumerate() {
                let step = (i + 1) as f64;
                let wire = scene(&fields(step));
                let pixels = if let Some(key) = selected {
                    assert!(
                        s.navigation
                            .as_ref()
                            .is_none_or(|n| n.editor(key).is_none())
                    );
                    let mut plain = Tree::for_session(0);
                    Publisher::new(0)
                        .apply(&wire, 1.)
                        .unwrap()
                        .install_at(&mut plain, at);
                    select(&mut plain);
                    draw(&mut plain, at).rasterize().unwrap()
                } else {
                    reference(&wire)
                };
                same(s, &pixels);
                assert!(s.hits.target_at(s.viewport, 1., 1.).is_none());
                let row = pixels
                    .chunks_exact(180 * 4)
                    .position(|row| row[..4] == [60, 0, 200, 255])
                    .unwrap();
                let (_, id, _, y) = s.hits.target_at(s.viewport, 1., row as f32 + 1.).unwrap();
                assert_eq!(id, 3);
                assert!((0. ..=2.).contains(&y));
            }
        }
    }
}

#[test]
fn size_and_scale_exits_fund_all_sampled_readers_but_gaps_need_no_new_strikes() {
    let at = Instant::now();
    let n = 1 + (64 * 1024 * 1024) / (text::Face::max_bundled_glyphs() * 22);
    let ids = (3..3 + n as u64).collect::<Vec<_>>();
    let policy = |tag| block(&[exit(scalar_spec(tag, &[0., 10.], 100., "linear", &[0]))]);
    let wire = upload(
        &[node(1, 4, block(&[]), &[2]), node(2, 3, policy(16), &ids)]
            .into_iter()
            .chain(ids.iter().map(|&id| node(id, 5, text("x"), &[])))
            .collect::<Vec<_>>(),
    );
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let remove = patch(2, 0, &[]);
    let err = p
        .apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
        .err()
        .unwrap();
    assert_eq!(err, storage::LIMIT);
    let scale = exit(scalar_spec(78, &[1., 2.], 100., "linear", &[0]));
    p.apply(&set(2, 3, block(&[scale])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    assert_eq!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap(),
        storage::LIMIT
    );
    p.apply(&set(2, 3, policy(49)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    assert_eq!(
        t.elements.slots[t.root.unwrap()]
            .stats
            .text_readers
            .sampled(),
        0
    );
}

#[test]
fn a_display_rebase_checks_later_keys_even_if_the_installed_policy_was_only_a_fade() {
    let at = Instant::now();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&doc(&[], &[fade()]), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let policy = exit(scalar_spec(16, &[0., 24., 1e38], 100., "linear", &[0]));
    p.apply(&set(2, 1, block(&[policy])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    assert!(
        t.refresh(180., 64., 4.)
            .unwrap_err()
            .contains("device range")
    );
    t.sample_motion(at + Duration::from_millis(25));
    t.refresh(180., 64., 1.5).unwrap();
    let mut expected = Tree::default();
    expected.upload(&doc(&[], &[number(16, 20.)])).unwrap();
    expected.refresh(180., 64., 1.5).unwrap();
    same(
        &t.seal().unwrap(),
        &expected.seal().unwrap().rasterize().unwrap(),
    );
}

#[test]
fn long_typography_tables_check_each_key_and_the_scale_of_the_installed_branch() {
    let at = Instant::now();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let mut d = Tree::default();
    let initial = doc(&[], &[number(78, 4.), fade()]);
    p.apply(&initial, 1.).unwrap().install_at(&mut t, at);
    d.upload(&initial).unwrap();
    let shown = draw(&mut t, at);
    let long = |key| {
        let mut rows = vec![block(&metrics(12., 0., 0.)); 33];
        rows[32] = key;
        set(2, 1, block(&[exit(keyframes(&rows, 320., "linear", &[0]))]))
    };
    for (row, msg) in [
        (metrics(-1., 0., 0.), "non-negative"),
        (metrics(12., -1e34, 1.), "device range"),
        (metrics(12., 0., f64::INFINITY), "finite"),
        (metrics(1e40, 0., 0.), "device range"),
        (
            [number(16, 12.), number(49, 4.), number(49, 2.)],
            "duplicate",
        ),
    ] {
        let bad = long(block(&row));
        assert!(p.apply(&bad, 1.).err().unwrap().contains(msg));
        assert!(d.patch(&bad).unwrap_err().contains(msg));
        assert_eq!(d.encode(), initial);
    }
    let remove = patch(2, 0, &[]);
    for key in [metrics(1e38, 0., 0.), metrics(12., 0., -5e32)] {
        p.apply(&long(block(&key)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        assert!(
            p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
                .err()
                .unwrap()
                .contains("device range")
        );
    }
    let good = long(block(&metrics(16., -2., 4.)));
    d.patch(&good).unwrap();
    p.apply(&good, 1.).unwrap().install_at(&mut t, at);
    let installed = draw(&mut t, at);
    p.apply_with_frame(&remove, 1., None, installed.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &installed.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    same(
        &draw(&mut t, at + Duration::from_millis(315)),
        &reference(&doc(&[], &metrics(14., -1., 2.))),
    );
}

#[test]
fn installed_typography_starts_at_default_or_inherited_metrics_and_preserves_overrides() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    for headroom in [0, 80] {
        for parent in [vec![], metrics(12., -1., 2.).to_vec()] {
            let mut p = Publisher::new(headroom);
            let mut t = Tree::for_session(headroom);
            let mut target = metrics(24., 3., -2.);
            target.reverse();
            let policy = table(&[block(&metrics(40., 8., 8.)), block(&target)]);
            let wire = doc(&parent, &[policy]);
            let start = reference(&doc(&parent, &[]));
            assert!(reference(&wire) == start);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
            let shown = draw(&mut t, at);
            same(&shown, &start);
            p.apply(&set(1, 4, block(&metrics(30., 4., 5.))), 1.)
                .unwrap()
                .install_at(&mut t, ms(1));
            drop(draw(&mut t, ms(1)));
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, ms(2));
            let first = draw(&mut t, ms(2));
            t.motion_endpoints().observe(ms(10));
            let half = draw(&mut t, ms(60));
            let last = draw(&mut t, ms(110));
            let midpoint = if parent.is_empty() {
                metrics(20., 1.5, -1.)
            } else {
                metrics(18., 1., 0.)
            };
            same(&last, &reference(&doc(&[], &target)));
            same(&half, &reference(&doc(&[], &midpoint)));
            same(&first, &start);
            same(&shown, &start);
        }
    }
}

//! The static symbolic row supplies the two destinations; static pixel rows
//! supply placement, ink and local picks at the independent phases.
use super::*;

fn row(font: f64) -> Bytes {
    block(&[px(1, 100.), px(2, 50.), number(4, 2.), number(16, font)])
}
fn doc(word: &str, font: f64, widths: [Bytes; 2], runs: bool) -> Bytes {
    with_tail(word, None, font, widths, runs)
}
fn with_tail(word: &str, tail: Option<&str>, font: f64, widths: [Bytes; 2], runs: bool) -> Bytes {
    let [a, b] = widths;
    let owner = |id, w, start, ms, color| {
        node(
            id,
            4,
            cell(
                w,
                color,
                runs.then(|| {
                    keyframes(
                        &[block(&[px(1, start)]), block(&[vec![1, 0]])],
                        ms,
                        "linear",
                        &[0],
                    )
                }),
            ),
            &[],
        )
    };
    let order: &[u64] = if tail.is_some() {
        &[2, 7, 4, 5]
    } else {
        &[2, 3, 4]
    };
    upload(
        &[
            node(1, 2, row(font), order),
            owner(2, a, 80., 1000., [255, 0, 0]),
            if tail.is_some() {
                node(
                    7,
                    4,
                    block(&[
                        vec![1, 1],
                        [vec![3, 0], 2f64.to_be_bytes().to_vec()].concat(),
                    ]),
                    &[3],
                )
            } else {
                node(3, 5, text(word), &[])
            },
            owner(4, b, 4., 2000., [0, 0, 255]),
        ]
        .into_iter()
        .chain(tail.map(|_| node(3, 5, text(word), &[])))
        .chain(tail.map(|s| node(5, 5, text(s), &[])))
        .collect::<Vec<_>>(),
    )
}
fn goals(word: &str, font: f64, s: f32) -> [f32; 2] {
    let mut plain = Tree::default();
    plain
        .upload_scaled(&doc(word, font, [vec![1, 0], vec![1, 0]], false), s)
        .unwrap();
    plain.refresh(100. * s, 50. * s, s).unwrap();
    [2, 4].map(|id| plain.layers.frames[plain.elements.ids[&id]].width)
}
#[test]
fn edits_refit_the_wrap_pool_from_measured_text_not_glyph_count_or_ink() {
    let full = doc("12", 12., [vec![1, 0], vec![1, 0]], true);
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_millis(ms);
    for s in [1., 1.5] {
        let mut t = Tree::for_session(0);
        let measured = storage::Storage::default();
        let cap = {
            let mut writer = Publisher::with_storage(0, measured.clone());
            let _offer = writer.apply(&full, s).unwrap();
            measured.workspace.bytes().0
        };
        let mut p =
            Publisher::with_storage(0, storage::Storage::with_limits(8 << 20, 3 * cap, 8 << 20));
        p.apply(&full, s).unwrap().install_at(&mut t, epoch);
        let sample = |t: &mut Tree, ms, word, font, a: f32, b: f32| {
            let widths = [a, b].map(|n| px(1, f64::from(n) / f64::from(s)));
            compare(t, at(ms), s, doc(word, font, widths, false))
        };
        let [a, b] = goals("12", 12., s);
        assert_eq!(a, b);
        let pin = sample(&mut t, 0, "12", 12., 80. * s, 4. * s);
        let pixels = pin.rasterize().unwrap();
        t.motion_endpoints().observe(epoch);
        let half = (4. * s + b) / 2.;
        drop(sample(&mut t, 1000, "12", 12., a, half));
        t.motion_endpoints().observe(at(1000));
        // A has finished. The longer label changes both destinations at B's
        // halfway mark; neither the text edit nor A's hold gives B a new clock.
        p.apply(&set(3, 5, text("1324")), s)
            .unwrap()
            .install_at(&mut t, at(1000));
        let [c, d] = goals("1324", 12., s);
        assert!(c < a && d < b);
        shapes::FillShares::take_wrap_edges();
        drop(sample(&mut t, 1000, "1324", 12., a, half));
        assert!(shapes::FillShares::take_wrap_edges() > 0);
        let (ma, mb) = ((a + c) / 2., (half + d) / 2.);
        let before = sample(&mut t, 1500, "1324", 12., ma, mb)
            .rasterize()
            .unwrap();
        p.apply(&set(3, 5, text("1234")), s)
            .unwrap()
            .install_at(&mut t, at(1500));
        assert_eq!([c, d], goals("1234", 12., s));
        let after = sample(&mut t, 1500, "1234", 12., ma, mb)
            .rasterize()
            .unwrap();
        assert!(
            before != after,
            "the equal-width edit must still repaint the label"
        );
        assert_eq!(shapes::FillShares::take_wrap_edges(), 0);
        // Only the parent declaration changes. Inherited metrics must be read
        // before fitting, even though no child text bytes were published.
        p.apply(&set(1, 2, row(18.)), s)
            .unwrap()
            .install_at(&mut t, at(1500));
        let [f, g] = goals("1234", 18., s);
        assert!(f < c && g < d);
        drop(sample(&mut t, 1500, "1234", 18., ma, mb));
        drop(sample(
            &mut t,
            1750,
            "1234",
            18.,
            (ma + f) / 2.,
            (mb + g) / 2.,
        ));
        let saved = t.encode();
        assert!(p.apply(&set(3, 5, text("two\nlines")), s).is_err());
        assert_eq!(
            p.apply(&set(3, 5, text(&"word".repeat(8000))), s)
                .err()
                .as_deref(),
            Some(storage::LIMIT)
        );
        assert!(saved == t.encode());
        drop(compare(
            &mut t,
            at(2000),
            s,
            doc("1234", 18., [vec![1, 0], vec![1, 0]], false),
        ));
        t.motion_endpoints().observe(at(2000));
        assert!(!t.motion_active());
        assert!(pin.rasterize().unwrap() == pixels);
    }
}

#[test]
fn one_refit_uses_both_edited_labels_and_the_rebased_strike() {
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_millis(ms);
    let old = ("i", "123");
    let new = ("this label no longer fits on the line", "WW");
    let fill = || [vec![1, 0], vec![1, 0]];
    let doc = |(first, tail), widths, runs| with_tail(first, Some(tail), 12., widths, runs);
    let goal = |words, scale| {
        let mut r = Tree::default();
        r.upload_scaled(&doc(words, fill(), false), scale).unwrap();
        r.refresh(100. * scale, 50. * scale, scale).unwrap();
        [2, 4].map(|id| r.layers.frames[r.elements.ids[&id]].width / scale)
    };
    let pixels = |a: f32, b: f32| [a, b].map(|v| px(1, f64::from(v)));
    p.apply(&doc(old, fill(), true), 1.)
        .unwrap()
        .install_at(&mut t, epoch);
    present_initial(&mut t, epoch, 100., 50., 1.);
    let [a, b] = goal(old, 1.);
    assert_eq!(a, b);
    let [a, b] = [(80. + a) / 2., 4. + (b - 4.) / 4.];
    drop(compare(&mut t, at(500), 1., doc(old, pixels(a, b), false)));
    // Fold two sparse writes before one layout. Never fit a mixed old/new line.
    for (id, word) in [(5, new.1), (3, new.0)] {
        p.apply(&set(id, 5, text(word)), 1.)
            .unwrap()
            .install_at(&mut t, at(500));
    }
    let [goal_a, goal_b] = goal(new, 2.);
    assert_eq!(goal_a, 100.);
    assert!(goal_b > b && goal_b < 100.);
    shapes::FillShares::take_endpoint_groups();
    drop(compare(&mut t, at(500), 2., doc(new, pixels(a, b), false)));
    assert_eq!(shapes::FillShares::take_endpoint_groups(), 1);
    drop(compare(
        &mut t,
        at(1250),
        2.,
        doc(new, pixels(goal_a, (b + goal_b) / 2.), false),
    ));
    drop(compare(&mut t, at(2000), 2., doc(new, fill(), false)));
    assert_eq!(shapes::FillShares::take_endpoint_groups(), 0);
}

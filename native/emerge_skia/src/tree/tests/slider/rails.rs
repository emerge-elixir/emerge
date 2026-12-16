use super::*;
use std::time::{Duration, Instant};

fn run(from: &[Bytes], to: &[Bytes]) -> Bytes {
    motion::keyframes(&[block(from), block(to)], 1000., "linear", &[0])
}

// The Row's children should divide the actual travel, not the sampled demand.
// A literal reference rail must omit width, just like the public builder.
fn rails(value: f64, sample: Option<(f64, [u8; 3])>) -> Bytes {
    let (u, ink) = sample.unwrap_or((0., [255, 0, 0]));
    let mut track = vec![px(2, 8.), vec![40, 1]];
    let mut filled = vec![px(2, 4. + 8. * u), color(ink), vec![40, 1]];
    if sample.is_none() {
        track.push(run(&[px(1, 4.)], &[px(1, 204.)]));
        filled.extend([
            run(
                &[px(1, 12.), px(2, 4.), number(31, 0.)],
                &[px(1, 212.), px(2, 12.), number(31, 8.)],
            ),
            state(46, &[color([0, 255, 0])]),
            state(59, &[color([255, 255, 0])]),
            state(60, &[color([0, 255, 255])]),
        ]);
    } else {
        filled.push(number(31, 8. * u));
    }
    let cell = |id, ink| node(id, 4, block(&[vec![1, 0], vec![2, 0], color(ink)]), &[]);
    upload(&[
        node(1, 13, attrs(0., 100., value, 1.), &[2, 3, 4]),
        node(2, 1, block(&track), &[5, 6]),
        node(3, 4, block(&filled), &[]),
        node(4, 4, block(&[px(1, 20.), px(2, 20.)]), &[]),
        cell(5, [0, 0, 180]),
        cell(6, [100, 0, 180]),
    ])
}

fn ordinary(wire: &[u8], width: f32) -> paint::Scene {
    let mut tree = Tree::default();
    tree.upload(wire).unwrap();
    tree.refresh(width, 40., 1.).unwrap();
    tree.seal().unwrap()
}

#[test]
fn rail_samples_keep_the_imposed_travel_through_resizing_and_selected_ink() {
    use interaction::styles::{Inbox, Selection};
    let start = Instant::now();
    let red = [255, 0, 0];
    let wire = rails(25., None);
    for headroom in [0, 80] {
        let (mut p, mut t) = (Publisher::new(headroom), Tree::for_session(headroom));
        p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
        let inbox = Inbox::default();
        let mut target = None;
        let pinned = [red, [0, 255, 0], [255, 255, 0], [0, 255, 255], red]
            .into_iter()
            .enumerate()
            .map(|(i, ink)| {
                let u = i as f64 / 4.;
                let now = start + Duration::from_millis(i as u64 * 250);
                let (width, value) = if i < 2 { (120., 25.) } else { (100., 75.) };
                if i == 2 {
                    p.apply(&set(1, 13, attrs(0., 100., value, 1.)), 1.)
                        .unwrap()
                        .install_at(&mut t, now);
                }
                if let Some(id) = target {
                    let mut sel = Selection::default();
                    if i < 4 {
                        sel.over.push(id);
                    }
                    if i == 2 || i == 3 {
                        sel.focus = Some(id);
                    }
                    if i == 3 {
                        sel.down = Some(id);
                    }
                    inbox.post(&sel);
                    assert!(inbox.collect(&mut t, true));
                }
                t.sample_motion(now);
                t.refresh(width, 40., 1.).unwrap();
                let scene = t.seal().unwrap();
                let expected = ordinary(&rails(value, Some((u, ink))), width)
                    .rasterize()
                    .unwrap();
                assert!(scene.rasterize().unwrap() == expected, "sample {i}");
                let key = |id| t.elements.ids[&id];
                let travel = width - 20.;
                let filled = travel * value as f32 / 100.;
                assert_eq!(t.layers.frames[key(5)].width, travel / 2.);
                for (id, sample, actual) in
                    [(2, 4. + 200. * u, travel), (3, 12. + 200. * u, filled)]
                {
                    assert_eq!(t.elements.attrs[key(id)].sizing.width, Length::Px(sample));
                    assert_eq!(t.layers.frames[key(id)].width, actual);
                }
                let edge = 10. + 8. * u as f32 + filled;
                let hit = |x| scene.hits.target_at(scene.viewport, x, 20.).unwrap();
                let (id, name, x, y) = hit(edge - 0.25);
                assert_eq!((name, x, y), (3, f64::from(filled) - 0.25, 2. + 4. * u));
                assert_eq!(hit(edge + 0.25).1, 2);
                if i == 0 {
                    target = Some(id);
                    assert!(ordinary(&wire, width).rasterize().unwrap() == expected);
                    t.motion_endpoints().observe(start);
                }
                (scene, expected)
            })
            .collect::<Vec<_>>();
        for (frame, expected) in pinned {
            assert!(frame.rasterize().unwrap() == expected);
        }
    }
}

#[test]
fn an_imposed_row_resplits_on_sparse_weight_gap_and_even_spacing_edits() {
    use crate::tree::tests::weighted::weight;
    let mut t = Tree::default();
    t.upload(&rails(25., Some((0., [255, 0, 0])))).unwrap();
    let check = |t: &mut Tree, first, second| {
        t.refresh(120., 40., 1.).unwrap();
        let frame = |id| t.layers.frames[t.elements.ids[&id]];
        assert_eq!(
            (frame(5).width, frame(6).x, frame(6).width),
            (first, 110. - second, second)
        );
    };
    check(&mut t, 50., 50.);
    t.patch(&set(5, 4, block(&[weight(1, 3.), vec![2, 0]])))
        .unwrap();
    check(&mut t, 75., 25.);
    let track = |even| set(2, 1, block(&[px(2, 8.), number(4, 8.), vec![37, even]]));
    t.patch(&track(0)).unwrap();
    check(&mut t, 69., 23.);
    t.patch(&track(1)).unwrap();
    check(&mut t, 75., 25.);
    for id in [5, 6] {
        t.patch(&set(id, 4, block(&[px(1, 12.), vec![2, 0]])))
            .unwrap();
    }
    check(&mut t, 12., 12.);
    t.patch(&track(0)).unwrap();
    t.refresh(120., 40., 1.).unwrap();
    assert_eq!(t.layers.frames[t.elements.ids[&6]].x, 30.);
}

#[test]
fn a_content_slider_measures_the_width_sample_before_imposing_rail_travel() {
    let doc = |sample: Option<f64>| {
        let host = block(&[
            number(80, 0.),
            number(81, 1.),
            number(82, 0.5),
            number(83, 0.),
            px(2, 40.),
            sample.map_or(vec![1, 1], |w| px(1, w)),
        ]);
        let field = match sample {
            None => run(
                &[px(1, 60.), number(31, 0.)],
                &[px(1, 100.), number(31, 4.)],
            ),
            Some(width) => number(31, (width - 60.) / 10.),
        };
        let rail = [px(2, 8.), color([0, 0, 255]), field];
        upload(&[
            node(1, 13, host, &[2, 3, 4]),
            node(2, 4, block(&rail), &[]),
            node(3, 4, block(&[px(2, 4.), color([0, 255, 0])]), &[]),
            node(
                4,
                4,
                block(&[px(1, 20.), px(2, 20.), color([255, 0, 0])]),
                &[],
            ),
        ])
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let at = Instant::now();
    p.apply(&doc(None), 1.).unwrap().install_at(&mut t, at);
    for i in 0..=4 {
        let width = 60. + 10. * i as f64;
        t.sample_motion(at + Duration::from_millis(250 * i));
        t.refresh(120., 40., 1.).unwrap();
        let scene = t.seal().unwrap();
        assert_eq!(t.layers.frames[t.elements.ids[&1]].width, width as f32);
        assert_eq!(
            t.layers.frames[t.elements.ids[&2]].width,
            width as f32 - 20.
        );
        assert!(
            scene.rasterize().unwrap() == ordinary(&doc(Some(width)), 120.).rasterize().unwrap()
        );
        t.motion_endpoints()
            .observe(at + Duration::from_millis(250 * i));
    }
}

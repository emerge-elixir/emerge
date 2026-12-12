use super::*;
use crate::tree::tests::motion::keyframes;
use std::time::{Duration, Instant};

fn quad(tag: u8, values: [f64; 4], factor: f64) -> Bytes {
    [tag, 1]
        .into_iter()
        .chain(values.into_iter().flat_map(|x| (x * factor).to_be_bytes()))
        .collect()
}
fn uniform(tag: u8, v: f64) -> Bytes {
    [vec![tag, 0], v.to_be_bytes().to_vec()].concat()
}
fn shadow(values: [f64; 4], factor: f64, inset: bool) -> Bytes {
    [52, 1]
        .into_iter()
        .chain(values.into_iter().flat_map(|v| (v * factor).to_be_bytes()))
        .chain([0, 0, 0, 255, inset.into()])
        .collect()
}
fn reference(wire: Bytes) -> Raster {
    let mut r = Raster::default();
    r.tree.upload(&wire).unwrap();
    draw(&mut r);
    r
}
fn compare(r: &Raster, plain: &Raster, factor: f64) {
    assert!(r.pixels() == plain.pixels());
    for (id, frame) in plain.tree.frames() {
        assert_eq!(bounds(r, id), frame, "id={id}");
    }
    let mut picked = false;
    for y in (0..170).step_by(3) {
        for x in (0..180).step_by(3) {
            let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
            let expected = plain
                .hit_at(x, y)
                .map(|(id, u, v)| (id, u / factor, v / factor));
            picked |= expected.is_some();
            assert_eq!(r.hit_at(x, y), expected, "at {x},{y}");
        }
    }
    assert!(picked);
}

#[test]
fn a_scaled_bounded_port_projects_pixel_keys_and_fractions_in_different_units() {
    let build = |k: f64, width: Bytes, position: Bytes| {
        upload(&[
            node(1, 4, block(&[uniform(3, 14. * k)]), &[2]),
            node(
                2,
                4,
                block(&[
                    width,
                    px(2, 32. * k),
                    quad(14, [1., 2., 3., 4.], k),
                    quad(13, [2., 4., 6., 8.], k),
                    vec![15, 0, 255, 0, 0],
                    shadow([1., -2., 3., 4.], k, false),
                    number(31, 3. * k),
                    number(32, -2. * k),
                    vec![8, 1],
                    position,
                    vec![40, 1],
                ]),
                &[3],
            ),
            node(3, 4, nearby::chip(54. * k, 26. * k, [0, 255, 0], true), &[]),
        ])
    };
    let nested = [
        vec![1, 5],
        px(1, 10.)[1..].to_vec(),
        vec![4],
        px(1, 20.)[1..].to_vec(),
        px(1, 30.)[1..].to_vec(),
    ]
    .concat();
    let fraction = [vec![85, 0], 0.5f64.to_be_bytes().to_vec()].concat();
    for (key, expected) in [(number(38, 5.), 7.5), (fraction, 30.)] {
        let mut r = Raster::default();
        r.tree.upload(&build(1., nested.clone(), key)).unwrap();
        r.draw(180., 170., 1.5).unwrap();
        let v = r.tree.layers.scroll.view(r.tree.elements.ids[&2]);
        assert_eq!(v.range, [60., 0.]);
        assert_eq!(v.offset(), [expected, 0.]);
        let plain = reference(build(1.5, px(1, 30.), number(38, expected.into())));
        compare(&r, &plain, 1.5);
    }
}

fn style(tag: u8, k: f64) -> Vec<Bytes> {
    let mut fields = match tag {
        46 => vec![
            quad(13, [1., 2., 3., 4.], k),
            quad(14, [1., 2., 3., 4.], k),
            vec![51, 1],
            number(16, 12. * k),
            number(49, k),
            number(50, 2. * k),
            vec![30, 1],
            number(31, -3. * k),
            number(32, 4. * k),
            shadow([1., -2., 3., 4.], k, false),
        ],
        59 => vec![
            uniform(13, 5. * k),
            uniform(14, 2. * k),
            vec![51, 2],
            number(16, 10. * k),
            number(35, 0.5),
            vec![30, 2],
            shadow([0., 0., 6., 1.], k, false),
        ],
        60 => vec![
            uniform(13, 2. * k),
            uniform(14, 1.5 * k),
            vec![51, 0],
            number(31, 3. * k),
            number(32, -2. * k),
            vec![30, 0],
            shadow([0.5, 1.5, 2., 0.5], k, true),
        ],
        _ => return vec![],
    };
    fields.extend([
        b"\x12\x00\x00\x09monospace".to_vec(),
        b"\x13\x00\x04bold".to_vec(),
        b"\x14\x00\x06italic".to_vec(),
    ]);
    fields
}
#[test]
fn selecting_each_style_scales_lengths_not_alignment_opacity_or_border_pattern() {
    use interaction::styles::{Inbox, Selection};
    let build = |k: f64, fields: Vec<Bytes>| {
        upload(&[
            node(
                1,
                4,
                block(&[uniform(3, 12. * k), number(16, 11. * k)]),
                &[2],
            ),
            node(
                2,
                4,
                block(
                    &[
                        px(1, 62. * k),
                        px(2, 36. * k),
                        vec![15, 0, 255, 0, 0],
                        color([255; 3]),
                        vec![40, 1],
                    ]
                    .into_iter()
                    .chain(fields)
                    .collect::<Vec<_>>(),
                ),
                &[3],
            ),
            node(3, 5, text("A B"), &[]),
        ])
    };
    let mut p = Publisher::new(0);
    let mut r = Raster::with_tree(Tree::for_session(0));
    let wire = build(
        1.,
        [46, 59, 60].map(|tag| state(tag, &style(tag, 1.))).into(),
    );
    p.apply(&wire, 2.).unwrap().install(&mut r.tree);
    r.draw(180., 170., 2.).unwrap();
    let key = r.target_at(40., 40.).unwrap().0;
    let inbox = Inbox::default();
    for tag in [46, 59, 60, 0, 46, 0] {
        let mut selection = Selection::default();
        match tag {
            46 => selection.over.push(key),
            59 => selection.focus = Some(key),
            60 => selection.down = Some(key),
            _ => {}
        }
        assert!(inbox.post(&selection));
        assert!(inbox.collect(&mut r.tree, false));
        r.draw(180., 170., 2.).unwrap();
        let plain = reference(build(2., style(tag, 2.)));
        compare(&r, &plain, 2.);
        assert_eq!(
            metric(&r, 3),
            if tag == 46 {
                24.
            } else if tag == 59 {
                20.
            } else {
                22.
            }
        );
    }
}

#[test]
fn loop_width_padding_and_translation_are_scaled_once_on_both_sides_of_reset() {
    let fields = |k: f64, t: f64| {
        [
            px(1, (20. + 20. * t) * k),
            uniform(3, (4. + 4. * t) * k),
            number(31, (3. + 6. * t) * k),
        ]
    };
    let build = |k: f64, fields: &[Bytes]| {
        upload(&[
            node(
                1,
                4,
                block(&[&[px(2, 32. * k), color([255, 0, 0]), vec![40, 1]], fields].concat()),
                &[2],
            ),
            node(
                2,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    for repeat in [false, true] {
        let spec = keyframes(
            &[block(&fields(1., 0.)), block(&fields(1., 1.))],
            240.,
            "linear",
            &[u8::from(repeat)],
        );
        let at = Instant::now();
        let mut r = Raster::with_tree(Tree::for_session(0));
        let mut p = Publisher::new(0);
        p.apply(&build(1., &[spec]), 2.)
            .unwrap()
            .install_at(&mut r.tree, at);
        for ms in [0, 120, 180, 240, 300] {
            let now = at + Duration::from_millis(ms);
            let elapsed = if repeat { ms % 240 } else { ms.min(240) };
            let t = elapsed as f64 / 240.;
            r.tree.sample_motion(now);
            r.draw(180., 170., 2.).unwrap();
            compare(&r, &reference(build(2., &fields(2., t))), 2.);
            r.tree.motion_endpoints().observe(now);
            assert_eq!(r.tree.motion_active(), repeat || ms < 240);
        }
    }
}

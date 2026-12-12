use super::*;
use crate::tree::tests::motion::scalar_spec;

fn shadow(x: f64, y: f64) -> Bytes {
    [52, 1]
        .into_iter()
        .chain([x, y, 0., 0.].into_iter().flat_map(f64::to_be_bytes))
        .chain([0, 0, 255, 0, 0])
        .collect()
}
fn tile(w: f64, h: f64, c: [u8; 3], extra: &[Bytes]) -> Bytes {
    block(
        &[px(1, w), px(2, h), color(c), vec![40, 1]]
            .into_iter()
            .chain(extra.iter().cloned())
            .collect::<Vec<_>>(),
    )
}
#[test]
fn a_sampled_shadowed_wrapper_does_not_repaint_or_steal_the_fixed_header() {
    for (angle, alpha) in [(0., 1.), (4., 1.), (0., 0.5), (4., 0.5)] {
        let bytes = upload(&[
            node(1, 3, block(&[px(1, 100.), px(2, 100.)]), &[2, 3]),
            node(2, 4, tile(100., 20., [255, 255, 0], &[]), &[]),
            node(
                3,
                3,
                tile(100., 80., [0, 0, 255], &[vec![7, 1], fraction(86, 0.5)]),
                &[4, 5, 7],
            ),
            node(4, 4, box_attrs(100., 10.), &[]),
            node(
                5,
                4,
                block(&[
                    px(1, 40.),
                    px(2, 40.),
                    number(33, angle),
                    number(35, alpha),
                    scalar_spec(31, &[4., 16.], 48., "linear", &[0]),
                ]),
                &[6],
            ),
            node(6, 4, tile(40., 40., [255, 0, 0], &[shadow(0., 6.)]), &[]),
            node(7, 4, block(&[px(1, 100.), px(2, 90.)]), &[]),
        ]);
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        Publisher::new(0)
            .apply(&bytes, 1.)
            .unwrap()
            .install_at(&mut t, start);
        let paint = |c: [u8; 3]| {
            if alpha == 1. {
                [c[0], c[1], c[2], 255]
            } else {
                [
                    c[0] / 2 + u8::from(c[0] != 0),
                    c[1] / 2 + u8::from(c[1] != 0),
                    127,
                    255,
                ]
            }
        };
        for ms in [0, 24, 48] {
            t.sample_motion(start + Duration::from_millis(ms));
            t.refresh(100., 100., 1.).unwrap();
            let scene = t.seal().unwrap();
            let pixels = scene.rasterize().unwrap();
            let xy = |x, y| &pixels[4 * (100 * y + x)..4 * (100 * y + x + 1)];
            assert_eq!(xy(30usize, 19usize), [255, 255, 0, 255]);
            assert_eq!(xy(30, 30), paint([255, 0, 0]));
            assert_eq!(xy(30, 43), paint([0, 255, 0]));
            assert_eq!(
                scene
                    .hits
                    .target_at(scene.viewport, 30., 19.)
                    .map(|(_, id, x, y)| (id, x, y)),
                Some((2, 30., 19.))
            );
            assert_eq!(scene.hits.target_at(scene.viewport, 30., 30.).unwrap().1, 6);
            if ms > 0 {
                assert!(
                    t.layers
                        .trace
                        .iter()
                        .all(|(p, _, _)| matches!(p, PaintContext | Compose | Project))
                );
            }
        }
    }
}

#[test]
fn an_offscreen_anchor_hides_its_menu_but_ordinary_shadow_reach_is_unchanged() {
    let bytes = upload(&[
        node(
            1,
            3,
            block(&[px(1, 100.), px(2, 40.), vec![7, 1]]),
            &[2, 3, 4],
        ),
        node(2, 4, tile(100., 40., [255, 255, 0], &[]), &[]),
        mounted(node(3, 4, block(&[px(1, 50.), px(2, 30.)]), &[]), &[(2, 5)]),
        node(4, 4, tile(30., 20., [255, 0, 0], &[shadow(55., -60.)]), &[]),
        node(5, 4, tile(35., 18., [0, 0, 255], &[]), &[]),
    ]);
    let mut r = Raster::default();
    r.tree.upload(&bytes).unwrap();
    let mut reference = Raster::default();
    reference.tree.layers.scroll.exhaustive = true;
    reference.tree.upload(&bytes).unwrap();
    for pos in [0., 0.4, 1., 0.] {
        let a = set(
            1,
            3,
            block(&[px(1, 100.), px(2, 40.), vec![7, 1], fraction(86, pos)]),
        );
        for t in [&mut r, &mut reference] {
            t.tree.patch(&a).unwrap();
            t.draw(100., 80., 1.).unwrap();
        }
        assert!(r.pixels() == reference.pixels());
        for (x, y) in [(10., 28.), (65., 17.), (50., 50.)] {
            assert_eq!(r.hit_at(x, y), reference.hit_at(x, y));
        }
        if pos == 0. {
            assert_eq!(r.hit_at(10., 28.), Some((2, 10., 28.)));
            assert_eq!(&r.pixels()[4 * 2810..4 * 2811], [255, 255, 0, 255]);
            assert_eq!(&r.pixels()[4 * 1765..4 * 1766], [0, 255, 0, 255]);
            assert_eq!(r.hit_at(65., 17.), Some((2, 65., 17.)));
        }
    }
}

fn link_shadows(offsets: &[(f64, f64)]) -> Bytes {
    let effects = offsets.iter().flat_map(|&(x, y)| {
        [x, y, 2., 2.]
            .into_iter()
            .flat_map(f64::to_be_bytes)
            .chain([0, 0, 0, 255, 0])
    });
    block(&[
        vec![40, 1],
        [52, offsets.len() as u8]
            .into_iter()
            .chain(effects)
            .collect(),
    ])
}

#[test]
fn inline_shadow_exports_respect_only_enabled_scroll_axes() {
    let port = |x: bool, y: bool| {
        block(&[
            px(1, 120.),
            px(2, 80.),
            vec![8, x.into()],
            vec![7, y.into()],
        ])
    };
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 4, port(false, false), &[2]),
            node(2, 7, block(&[px(1, 70.), number(16, 20.)]), &[3]),
            node(3, 4, link_shadows(&[(110., 0.), (0., 70.)]), &[4]),
            node(4, 5, text("AA BB CC DD"), &[]),
        ]))
        .unwrap();
    for (x, y) in [
        (false, false),
        (true, false),
        (true, true),
        (false, true),
        (false, false),
    ] {
        r.tree.patch(&set(1, 4, port(x, y))).unwrap();
        draw(&mut r);
        let fragments = r.tree.layers.paragraphs.fragments(r.tree.elements.ids[&2]);
        assert_eq!(fragments.len(), 4);
        assert!(fragments[2].bounds.y > fragments[0].bounds.y);
        let pixels = r.pixels().as_chunks::<4>().0;
        let blue = |x: usize, y: usize| pixels[y * 180 + x] == [0, 0, 255, 255];
        assert!(blue(115, 10));
        assert!(blue(10, 75));
        for (u, v, visible) in [(130, 10, !x), (130, 35, !x), (10, 85, !y), (10, 105, !y)] {
            assert_eq!(blue(u, v), visible, "axes {x}/{y} at {u},{v}");
            if !visible {
                assert_eq!(pixels[v * 180 + u], [0; 4]);
            }
            assert_eq!(r.hit_at(u as f32, v as f32), None);
        }
        assert_eq!(r.hit_at(2., 2.), Some((3, 2., 2.)));
        check_fresh(&r);
    }
}

#[test]
fn a_wholly_offscreen_paragraph_can_still_cast_ink_into_the_port() {
    let port = |pos| block(&[px(1, 80.), px(2, 40.), vec![7, 1], fraction(86, pos)]);
    let doc = upload(&[
        node(1, 3, port(0.), &[2, 3]),
        node(2, 4, box_attrs(80., 160.), &[]),
        node(3, 7, block(&[px(1, 45.), number(16, 20.)]), &[4]),
        node(4, 4, link_shadows(&[(0., -180.)]), &[5]),
        node(5, 5, text("AA BB"), &[]),
    ]);
    let mut r = Raster::default();
    let mut all = Raster::default();
    all.tree.layers.scroll.exhaustive = true;
    for t in [&mut r, &mut all] {
        t.tree.upload(&doc).unwrap();
    }
    for (pos, offset, visible) in [
        (0., -180., true),
        (0., -60., false),
        (0., -180., true),
        (1., -180., false),
        (0., -180., true),
    ] {
        for t in [&mut r, &mut all] {
            t.tree.patch(&set(1, 3, port(pos))).unwrap();
            t.tree
                .patch(&set(4, 4, link_shadows(&[(0., offset)])))
                .unwrap();
            t.draw(80., 40., 1.).unwrap();
        }
        assert!(r.pixels() == all.pixels());
        assert_eq!(r.hit_at(8., 12.), all.hit_at(8., 12.));
        assert_eq!(
            r.pixels().as_chunks::<4>().0.contains(&[0, 0, 255, 255]),
            visible
        );
        if pos == 0. {
            assert!(bounds(&r, 3).y > 40.);
            let words = r.tree.layers.paragraphs.fragments(r.tree.elements.ids[&3]);
            assert!(words[1].bounds.y > words[0].bounds.y);
            let expected = if visible {
                [0, 0, 255, 255]
            } else {
                [1, 2, 3, 255]
            };
            assert_eq!(r.pixels().as_chunks::<4>().0[12 * 80 + 8], expected);
            assert_eq!(r.hit_at(8., 12.), Some((2, 8., 12.)));
        } else {
            assert_eq!(r.hit_at(8., 12.).unwrap().0, 4);
        }
    }
}

#[test]
fn wrapped_card_glows_reach_padding_and_trailing_space_without_extending_hits() {
    use super::super::boundaries::{shadow as cast, uniform};
    let card = |id, glow| {
        let fields = [px(1, 300.), px(2, 110.), color([45, 45, 68]), vec![40, 1]];
        let (size, ink) = match id {
            10 => (2., [0, 0, 255, 255]),
            11 => (4., [0, 0, 255, 255]),
            12 => (7., [0, 255, 192, 203]),
            13 => (5., [0, 0, 0, 255]),
            25 => (3., [0, 255, 0, 255]),
            _ => (0., [0; 4]),
        };
        let outer = || cast([0., 0., size * 2., size], &ink, false);
        let decor = if id == 25 {
            let inset = cast([2., 2., 8., 0.], &[0, 128, 0, 128], true);
            let shadows = if glow {
                [vec![52, 2], outer(), inset].concat()
            } else {
                [vec![52, 1], inset].concat()
            };
            vec![
                uniform(13, 10.),
                uniform(14, 2.),
                vec![15, 0, 0, 255, 255],
                vec![51, 2],
                shadows,
            ]
        } else if glow && size > 0. {
            vec![uniform(13, 8.), [vec![52, 1], outer()].concat()]
        } else {
            vec![uniform(13, 8.)]
        };
        block(&[&fields[..], &decor].concat())
    };
    for nested in [false, true] {
        let (pad, h, first) = if nested {
            (16., 760., 84.)
        } else {
            (20., 360., 0.)
        };
        let width = 980. - 2. * pad;
        let panel = block(&[
            px(1, 980.),
            px(2, h),
            number(31, 20.),
            number(32, 20.),
            uniform(13, 12.),
            uniform(3, pad),
            color([35, 35, 55]),
            vec![7, 1],
        ]);
        let row = block(&[px(1, width), number(4, 12.)]);
        let gap = |id, height| node(id, 4, block(&[px(1, width), px(2, height)]), &[]);
        let ids = if nested { vec![3, 4, 5, 6] } else { vec![3, 4] };
        let top = [10, 11, 12, 13, 14, if nested { 15 } else { 25 }];
        let bottom = &[20, 21, 22, 23, 24, 25];
        let nodes = [
            node(1, 3, panel, &[2]),
            node(
                2,
                3,
                block(&[px(1, width), px(2, h + 160. - 2. * pad)]),
                &ids,
            ),
            gap(3, first),
            node(4, 2, row.clone(), &top),
        ];
        let second = nested.then(|| [gap(5, 168.), node(6, 2, row, bottom)]);
        let cards = top
            .into_iter()
            .chain(nested.then_some(*bottom).into_iter().flatten());
        let bytes = upload(
            &nodes
                .into_iter()
                .chain(second.into_iter().flatten())
                .chain(cards.map(|id| node(id, 4, card(id, true), &[])))
                .collect::<Vec<_>>(),
        );
        let mut r = Raster::default();
        r.tree.upload(&bytes).unwrap();
        let draw = |r: &mut Raster| {
            r.draw(1040., (h + 60.) as f32, 1.).unwrap();
        };
        let at = |r: &Raster, x: usize, y: usize| r.pixels().as_chunks::<4>().0[y * 1040 + x];
        draw(&mut r);
        assert_eq!(view(&r, 1).range, [0., 160.]);
        let original = r.pixels().to_vec();
        let probes = if nested {
            [(10, 32, 175), (13, 32, 297), (25, 966, 697)]
        } else {
            [(10, 36, 95), (13, 36, 217), (25, 968, 217)]
        };
        for (id, x, y) in probes {
            let lit = at(&r, x, y);
            let inside = if id == 25 { x - 16 } else { x + 16 };
            assert_eq!(r.hit_at(x as f32, y as f32), None);
            assert_eq!(r.hit_at(inside as f32, y as f32).unwrap().0, id);
            for glow in [false, true] {
                r.tree.patch(&set(id, 4, card(id, glow))).unwrap();
                draw(&mut r);
                let sample = at(&r, x, y);
                if glow {
                    assert_eq!(sample, lit);
                } else {
                    assert_eq!(sample, [35, 35, 55, 255]);
                    assert!(
                        sample.into_iter().zip(lit).any(|(a, b)| a.abs_diff(b) > 6),
                        "{id} {lit:?}"
                    );
                }
            }
        }
        let (_, x, y) = probes[2];
        let glow = at(&r, x, y);
        assert!(set_input(&mut r.tree, 1, [0., 1.], 1, None));
        draw(&mut r);
        assert_eq!(at(&r, x, y - 160), glow);
        assert_eq!(r.hit_at(x as f32, (y - 160) as f32), None);
        assert!(set_input(&mut r.tree, 1, [0., 0.], 2, None));
        draw(&mut r);
        assert!(r.pixels() == original);
    }
}

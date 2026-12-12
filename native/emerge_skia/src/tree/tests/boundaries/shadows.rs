use super::*;
use crate::tree::tests::motion::materials::gradient;

fn surface(nodes: &[Bytes]) -> Raster {
    let mut r = Raster::default();
    r.tree.upload(&upload(nodes)).unwrap();
    draw(&mut r);
    r
}
fn at(r: &Raster, x: usize, y: usize) -> [u8; 4] {
    r.pixels().as_chunks::<4>().0[y * 180 + x]
}
fn tile([x, y, w, h]: [f64; 4], fields: &[Bytes]) -> Bytes {
    let rect = [
        px(1, w),
        px(2, h),
        number(31, x),
        number(32, y),
        vec![40, 1],
    ];
    block(&[&rect[..], fields].concat())
}
fn cast(geometry: [f64; 4], ink: &[u8]) -> Bytes {
    [vec![52, 1], shadow(geometry, ink, false)].concat()
}
const BLACK: &[u8] = &[0, 0, 0, 0];
const CLEAR: &[u8] = &[12, 0, 1, 255, 255, 255, 0];

#[test]
fn a_gradient_shadow_uses_its_alpha_once_across_blur_offset_and_corner_changes() {
    let stops = gradient(&[[0, 0, 255, 128], [255, 0, 0, 128], [0, 255, 0, 128]], 25.);
    for radii in [[0.; 4], [12., 0., 4., 8.]] {
        for (x, y) in [(0., 0.), (3., -2.)] {
            for blur in [0., 6.] {
                let a = tile(
                    [12., 12., 40., 28.],
                    &[corners(13, radii), cast([x, y, blur, 2.], &stops[1..])],
                );
                let r = surface(&[node(1, 4, a, &[])]);
                let [red, _, _, alpha] = at(&r, 32, 26);
                assert!((120..=128).contains(&alpha) && red > 110);
                assert!(at(&r, 18, 19)[2] > 60);
                assert!(at(&r, 46, 33)[1] > 60);
                if blur == 0. {
                    let corner = at(&r, (11. + x) as usize, (11. + y) as usize);
                    assert_eq!(corner[3] == 0, radii[0] != 0.);
                }
            }
        }
    }
}

#[test]
fn two_translucent_shadows_stack_in_declaration_order() {
    let blue = shadow([0.; 4], &[1, 0, 0, 255, 128], false);
    let red = shadow([0.; 4], &[1, 255, 0, 0, 128], false);
    for (first, last, expected) in [
        (&blue, &blue, [0, 0, 192, 192]),
        (&blue, &red, [128, 0, 64, 192]),
        (&red, &blue, [64, 0, 128, 192]),
    ] {
        let both = [&[52, 2][..], first, last].concat();
        let r = surface(&[node(1, 4, tile([12., 12., 24., 24.], &[both]), &[])]);
        assert_eq!(at(&r, 24, 24), expected);
    }
}

#[test]
fn transparent_boxes_reveal_the_whole_shadow_and_glow_on_all_sides() {
    for radius in [0., 8.] {
        let a = tile(
            [12., 12., 24., 24.],
            &[
                uniform(13, radius),
                cast([0., 0., 6., 2.], &[0, 199, 90, 90]),
            ],
        );
        let r = surface(&[node(1, 4, a, &[])]);
        for y in 20..28 {
            for x in 20..28 {
                assert!(at(&r, x, y)[3] > 240);
            }
        }
        assert!(at(&r, 9, 24)[3] > 0);
    }
    for (frame, blur, center, halo) in [
        (
            [20., 15., 30., 15.],
            6.,
            (35, 22),
            [(17, 22), (53, 22), (35, 12), (35, 33)],
        ),
        (
            [40., 30., 80., 30.],
            4.,
            (80, 45),
            [(37, 45), (123, 45), (80, 27), (80, 63)],
        ),
    ] {
        let a = tile(
            frame,
            &[
                CLEAR.to_vec(),
                uniform(13, 8.),
                cast([0., 0., blur, 2.], BLACK),
            ],
        );
        let r = surface(&[
            node(1, 4, block(&[px(1, 180.), px(2, 100.)]), &[2]),
            node(2, 4, a, &[]),
        ]);
        assert!(at(&r, center.0, center.1)[3] > 240);
        for (x, y) in halo {
            assert!(at(&r, x, y)[3] > 0);
            assert_eq!(r.hit_at(x as f32, y as f32), None);
        }
    }
}

#[test]
fn a_half_alpha_body_shares_opacity_but_not_its_clip_or_picks_with_the_halo() {
    let white = tile(
        [20., 15., 30., 15.],
        &[
            color([255; 3]),
            number(35, 0.5),
            cast([0., 0., 0., 4.], BLACK),
        ],
    );
    let r = surface(&[
        node(1, 4, block(&[px(1, 100.), px(2, 50.), vec![7, 1]]), &[2]),
        node(2, 4, white, &[]),
    ]);
    assert_eq!(at(&r, 15, 22), [0; 4]);
    assert_eq!(at(&r, 18, 22), [0, 0, 0, 128]);
    assert_eq!(at(&r, 25, 22), [128; 4]);
    assert_eq!(r.hit_at(18., 22.), None);
    assert_eq!(r.hit_at(25., 22.), Some((2, 5., 7.)));

    let red = tile(
        [0., 0., 100., 100.],
        &[
            color([255, 0, 0]),
            number(35, 0.5),
            cast([30., 0., 0., 0.], BLACK),
        ],
    );
    let r = surface(&[
        node(
            1,
            4,
            block(&[px(1, 100.), px(2, 100.), uniform(13, 24.)]),
            &[2],
        ),
        node(2, 4, block(&[px(1, 100.), px(2, 100.)]), &[3]),
        node(3, 4, red, &[]),
    ]);
    assert_eq!(at(&r, 1, 1), [0; 4]);
    assert_eq!(at(&r, 50, 50), [128, 0, 0, 128]);
    assert_eq!(at(&r, 110, 50), [0, 0, 0, 128]);
    assert_eq!(r.hit_at(1., 1.), None);
    assert_eq!(r.hit_at(50., 50.), Some((3, 50., 50.)));
    assert_eq!(r.hit_at(110., 50.), None);
}

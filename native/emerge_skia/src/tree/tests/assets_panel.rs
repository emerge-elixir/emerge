//! The Assets page has two independent wrap decisions downstream of the same
//! horizontal offer. A long label must not force either section to stay wide.
use super::*;

fn uniform(tag: u8, n: f64) -> Bytes {
    [vec![tag, 0], n.to_be_bytes().to_vec()].concat()
}
fn label(id: u64, s: &str) -> Bytes {
    node(id, 5, block(&[number(16, 12.), text(s)[2..].to_vec()]), &[])
}
fn icon(id: u64, size: f64) -> Bytes {
    node(
        id,
        9,
        block(&[
            px(1, size),
            px(2, size),
            images::path("test_assets/single_axis_square.svg"),
        ]),
        &[],
    )
}
fn weather(id: u64, rich: bool) -> Vec<Bytes> {
    let style = [
        px(1, 118.),
        uniform(3, 10.),
        uniform(14, 1.),
        color([20, 140, 170]),
        vec![40, 1],
    ];
    if !rich {
        return vec![node(
            id,
            4,
            block(&[&style[..], &[px(2, 60.)]].concat()),
            &[],
        )];
    }
    vec![
        node(id, 4, block(&style), &[id + 1]),
        node(
            id + 1,
            3,
            block(&[number(4, 8.)]),
            &[id + 2, id + 3, id + 5, id + 6, id + 7, id + 8],
        ),
        label(id + 2, "Mon"),
        node(
            id + 3,
            4,
            block(&[px(1, 58.), px(2, 58.), uniform(3, 8.)]),
            &[id + 4],
        ),
        icon(id + 4, 42.),
        label(id + 5, "Sunny"),
        label(id + 6, "HI 22C 72F"),
        label(id + 7, "LO 13C 55F"),
        label(id + 8, "precip 5%"),
    ]
}
fn svg(id: u64, rich: bool) -> Vec<Bytes> {
    let style = [
        px(1, 300.),
        uniform(3, 12.),
        color([230, 130, 30]),
        vec![40, 1],
    ];
    if !rich {
        return vec![node(
            id,
            4,
            block(&[&style[..], &[px(2, 140.)]].concat()),
            &[],
        )];
    }
    [
        node(id, 4, block(&style), &[id + 1]),
        node(
            id + 1,
            3,
            block(&[number(4, 10.)]),
            &[id + 2, id + 3, id + 4],
        ),
        label(id + 2, "Sun"),
        label(
            id + 3,
            "Bright icon reused from forecast cells to oversized hero scale.",
        ),
        node(
            id + 4,
            1,
            block(&[vec![1, 0], number(4, 8.)]),
            &[id + 5, id + 7, id + 9],
        ),
    ]
    .into_iter()
    .chain(
        [24., 48., 80.]
            .into_iter()
            .enumerate()
            .flat_map(|(i, size)| {
                let slot = id + 5 + i as u64 * 2;
                [
                    node(
                        slot,
                        4,
                        block(&[px(1, 86.), px(2, 118.), uniform(3, 8.)]),
                        &[slot + 1],
                    ),
                    icon(slot + 1, size),
                ]
            }),
    )
    .collect()
}
const DAYS: [u64; 7] = [100, 110, 120, 130, 140, 150, 160];
const SVGS: [u64; 3] = [200, 220, 240];
fn page(rich: bool) -> Bytes {
    let fill = || vec![1, 0];
    let band = |id, h| node(id, 4, block(&[fill(), px(2, h)]), &[]);
    let sections = [
        node(
            1,
            3,
            block(&[fill(), vec![2, 0], uniform(3, 20.), number(4, 16.)]),
            &[2, 3, 4],
        ),
        band(2, if rich { 82. } else { 80. }),
        band(4, 180.),
        node(3, 1, block(&[fill(), vec![2, 0], number(4, 16.)]), &[5, 6]),
        node(
            5,
            3,
            block(&[px(1, 220.), vec![2, 0], uniform(3, 12.)]),
            &[],
        ),
        node(
            6,
            4,
            block(&[fill(), vec![2, 0], uniform(3, 16.), vec![7, 1]]),
            &[7],
        ),
        node(
            7,
            3,
            block(&[fill(), number(4, 16.)]),
            if rich { &[16, 17, 8, 12] } else { &[8, 12] },
        ),
        node(
            8,
            4,
            block(&[fill(), uniform(3, 16.), uniform(14, 1.)]),
            if rich { &[9] } else { &[10] },
        ),
        node(10, 4, block(&[fill(), uniform(3, 10.)]), &[11]),
        node(11, 2, block(&[fill(), number(4, 10.)]), &DAYS),
        node(
            12,
            3,
            block(&[fill(), number(4, 12.)]),
            if rich { &[18, 19, 13] } else { &[13] },
        ),
        node(
            13,
            4,
            block(&[bounded::bound(1, 4, 960., None, false), vec![5, 1]]),
            &[14],
        ),
        node(14, 2, block(&[fill(), number(4, 12.)]), &SVGS),
    ];
    let headings = rich.then(|| {
        [
            label(16, "Assets"),
            label(
                17,
                concat!(
                    "Assets resolve from application or runtime paths and render through ",
                    "images, backgrounds, fonts and local vector icons at multiple scales."
                ),
            ),
            node(9, 3, block(&[number(4, 14.)]), &[15, 10]),
            node(15, 1, block(&[fill(), number(4, 12.)]), &[20, 21]),
            node(20, 3, block(&[fill()]), &[22]),
            label(22, "Weekly forecast"),
            label(21, "North Shore"),
            label(18, "SVG scaling"),
            label(
                19,
                "The same icon files stay crisp across compact and large card slots.",
            ),
        ]
    });
    upload(
        &sections
            .into_iter()
            .chain(headings.into_iter().flatten())
            .chain(DAYS.into_iter().flat_map(|id| weather(id, rich)))
            .chain(SVGS.into_iter().flat_map(|id| svg(id, rich)))
            .collect::<Vec<_>>(),
    )
}
fn check(r: &Raster, w: f32) {
    let panel = w - 276.;
    let page = panel - 32.;
    let svg = page.min(960.);
    for (id, width) in [
        (6, panel),
        (7, page),
        (8, page),
        (10, page - 34.),
        (11, page - 54.),
        (12, page),
        (13, svg),
        (14, svg),
    ] {
        assert_eq!(bounds(r, id).width, width, "id {id} at {w}");
    }
    assert_eq!(bounds(r, 13).x, bounds(r, 7).x + (page - svg) * 0.5);
    for (row, cards, columns, step, gap) in [
        (11, DAYS.as_slice(), 5, 128., 10.),
        (14, SVGS.as_slice(), 2, 312., 12.),
    ] {
        let origin = bounds(r, row);
        let n = if w == 1490. { cards.len() } else { columns };
        for (i, &id) in cards.iter().enumerate() {
            let f = bounds(r, id);
            assert_eq!(f.width, step - gap);
            assert_eq!(f.x, origin.x + (i % n) as f32 * step, "card {id} at {w}");
            assert_eq!(
                f.y,
                origin.y + (i / n) as f32 * (f.height + gap),
                "card {id} at {w}"
            );
        }
    }
}
#[test]
fn weather_and_svg_wrapping_keep_their_own_insets_and_line_gaps() {
    let mut r = Raster::default();
    r.tree.upload(&page(false)).unwrap();
    r.draw(1024., 768., 1.).unwrap();
    check(&r, 1024.);
    assert_eq!(bounds(&r, 100).height, 60.);
    assert_eq!(bounds(&r, 200).height, 140.);
}
#[test]
fn both_assets_sections_rewrap_on_resize_and_undo_like_a_cold_mount() {
    let wire = page(true);
    let mount = || {
        let mut r = Raster::default();
        r.tree.upload(&wire).unwrap();
        let mut loader = images::loader();
        while r.tree.needs_images() {
            images::load(&mut r.tree, &mut loader);
        }
        r
    };
    let mut warm = mount();
    for (index, (w, h)) in [(1490., 924.), (1007., 974.), (1490., 924.)]
        .into_iter()
        .enumerate()
    {
        let mut cold = mount();
        cold.draw(w, h, 1.).unwrap();
        check(&cold, w);
        warm.draw(w, h, 1.).unwrap();
        check(&warm, w);
        for (id, frame) in cold.tree.frames() {
            assert_eq!(bounds(&warm, id), frame, "id {id}");
        }
        for (i, id) in [160, 240].into_iter().enumerate() {
            for r in [&mut warm, &mut cold] {
                let f = bounds(r, id);
                let port = bounds(r, 6);
                let k = r.tree.elements.ids[&6];
                let range = r.tree.layers.scroll.view(k).range[1];
                let y = if range > 0. {
                    ((f.y - port.y - 24.) / range).clamp(0., 1.)
                } else {
                    0.
                };
                scrolling::set_input(
                    &mut r.tree,
                    6,
                    [0., y.into()],
                    (2 * index + i + 1) as u64,
                    None,
                );
                r.draw(w, h, 1.).unwrap();
                let dy = r.tree.layers.scroll.view(k).offset()[1];
                assert_eq!(r.hit_at(f.x + 4., f.y + 4. - dy), Some((id, 4., 4.)));
            }
            assert!(warm.pixels() == cold.pixels());
            assert!(warm.pixels().as_chunks::<4>().0.contains(&[255, 0, 0, 255]));
        }
    }
}

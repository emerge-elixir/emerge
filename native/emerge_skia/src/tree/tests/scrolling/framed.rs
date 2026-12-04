//! The stationary header and the recorded list share one input/render scene.
use super::*;

pub(in crate::tree::tests) fn fixture(n: u64) -> Bytes {
    let rows = (0..n).map(|i| 10 + 3 * i).collect::<Vec<_>>();
    let fill = || vec![vec![1, 0], vec![2, 0]];
    let pad = |v: f64| [3, 0].into_iter().chain(v.to_be_bytes()).collect::<Bytes>();
    upload(
        &[
            node(1, 3, block(&fill()), &[2, 5]),
            node(2, 1, block(&[vec![1, 0]]), &[3]),
            node(
                3,
                4,
                block(&[pad(8.), vec![40, 1], color([0, 72, 78])]),
                &[4],
            ),
            node(4, 5, text("Departures"), &[]),
            node(5, 3, block(&[vec![1, 0], vec![2, 0], vec![7, 1]]), &rows),
        ]
        .into_iter()
        .chain(rows.iter().enumerate().flat_map(|(i, &r)| {
            [
                node(
                    r,
                    1,
                    block(&[
                        vec![1, 0],
                        pad(4. + (i % 5) as f64),
                        vec![40, 1],
                        color([i as u8, 93, 33]),
                    ]),
                    &[r + 1],
                ),
                node(
                    r + 1,
                    4,
                    block(&[pad(3.), number(16, 10. + (i % 3) as f64)]),
                    &[r + 2],
                ),
                node(r + 2, 5, text("West Terminal"), &[]),
            ]
        }))
        .collect::<Vec<_>>(),
    )
}

#[test]
fn responsive_header_and_variable_rows_match_exhaustive_with_old_readers() {
    let wire = fixture(256);
    let mut w = Publisher::new(80);
    let mut live = Tree::for_session(0);
    w.apply_at(&wire, 1., Some(176.))
        .unwrap()
        .install(&mut live);
    assert!(live.layers.parts.is_framed() && live.layers.parts.compact());
    let mut cold = Tree::default();
    cold.layers.scroll.exhaustive = true;
    cold.upload(&wire).unwrap();
    let mut pin = None;
    for (serial, (h, scale, offset)) in [
        (176., 1., 0.),
        (176., 1., 7430.25),
        (218., 1.25, 4410.5),
        (176., 1., 0.),
    ]
    .into_iter()
    .enumerate()
    {
        for t in [&mut live, &mut cold] {
            t.refresh(320., h, scale).unwrap();
            if serial != 0 {
                recordings::move_to(t, 5, offset, serial as u64);
            }
            t.refresh(320., h, scale).unwrap();
        }
        let a = live.seal().unwrap();
        let b = cold.seal().unwrap();
        let pixels = a.rasterize().unwrap();
        let reference = b.rasterize().unwrap();
        assert_eq!(
            pixels.iter().zip(reference).position(|(a, b)| *a != b),
            None,
            "scroll {serial}"
        );
        for y in 0..h as u32 {
            let hit = |s: &paint::Scene| {
                s.hits
                    .listener_at(s.viewport, 8., y as f32 + 0.25)
                    .map(|l| (l.id, l.local))
            };
            assert_eq!(hit(&a), hit(&b), "y={y} step {serial}");
        }
        if serial == 0 {
            pin = Some((a, pixels));
        }
    }
    let (old, pixels) = pin.unwrap();
    // A fixed row in a natural-height order invalidates this pitch proof. Fund the fallback before
    // installing the declaration, including with another scene still pinned.
    let edit = set(10, 1, block(&[vec![1, 0], px(2, 20.), vec![40, 1]]));
    w.apply_at(&edit, 1., Some(176.))
        .unwrap()
        .install(&mut live);
    assert!(!live.layers.parts.is_framed() && !live.layers.parts.compact());
    live.refresh(320., 176., 1.).unwrap();
    assert!(old.rasterize().unwrap() == pixels);
}

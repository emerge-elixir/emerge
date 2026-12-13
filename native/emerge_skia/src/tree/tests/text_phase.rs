use super::*;
use std::sync::Arc;

#[test]
fn recorded_italic_ink_matches_direct_text_after_fractional_scroll() {
    check_text_phase(|s| s.rasterize().unwrap(), false);
}

// Compare each painter with itself. Outline coverage is not raster hinting.
pub(crate) fn check_text_phase(mut draw: impl FnMut(&Scene) -> Vec<u8>, gpu: bool) {
    for (label, size, angle, scale) in [
        ("WWW", 18., 0., 1.),
        ("Up: 0", 14., 0., 1.),
        ("Up: 0", 14., 0., 1.25),
        ("Up: 0", 14., 90., 1.),
    ] {
        let style = if label == "WWW" { "italic" } else { "normal" };
        let run = node(
            3,
            5,
            block(&[
                text(label)[2..].to_vec(),
                number(16, size),
                [vec![20, 0, style.len() as u8], style.as_bytes().to_vec()].concat(),
                number(31, if label == "WWW" { 4. } else { 12. }),
                number(33, angle),
                number(34, scale),
            ]),
            &[],
        );
        let gap = |height| node(2, 4, block(&[px(2, height)]), &[]);
        let mut t = Tree::for_session(0);
        let doc = upload(&[
            node(
                1,
                3,
                block(&[px(1, 64.), px(2, 32.), vec![7, 1], vec![89, 0, 16, 2]]),
                &[2, 3, 4],
            ),
            gap(5340.),
            run.clone(),
            node(4, 4, block(&[px(2, 80.)]), &[]),
        ]);
        Publisher::new(0).apply(&doc, 1.).unwrap().install(&mut t);
        t.refresh(64., 32., 1.).unwrap();
        let at = |t: &mut Tree, offset, serial| {
            scrolling::recordings::move_to(t, 1, offset, serial);
            t.refresh(64., 32., 1.).unwrap();
            let scene = t.seal().unwrap();
            let mut plain = Tree::default();
            let y = 5340.0_f32 - offset as f32;
            plain
                .upload(&upload(&[
                    node(1, 3, block(&[px(1, 64.), px(2, 32.)]), &[2, 3]),
                    gap(y.into()),
                    run.clone(),
                ]))
                .unwrap();
            plain.refresh(64., 32., 1.).unwrap();
            (scene, plain.seal().unwrap())
        };
        let (initial, direct) = at(&mut t, 5336., 1);
        assert!(t.output.recorded()[0] > 0);
        let first = draw(&initial);
        let ink = first.as_chunks::<4>().0;
        assert!(ink.iter().filter(|p| p[3] > 8).count() > 40);
        if label == "WWW" {
            // Neither side of the scrolling port can hide a clipped overhang.
            let rows = ink.as_chunks::<64>().0;
            assert!(rows.iter().all(|row| row[0][3] == 0 && row[63][3] == 0));
            assert!(rows.iter().any(|row| row[53..].iter().any(|p| p[3] > 8)));
        }
        assert!(
            first == draw(&direct),
            "{label}, angle={angle}, scale={scale}"
        );
        for (i, offset) in [5335.513, 5336.].into_iter().enumerate() {
            let (warm, plain) = at(&mut t, offset, 2 + i as u64);
            assert!(Arc::ptr_eq(&initial.drawing, &warm.drawing));
            assert_eq!(t.output.recorded(), [0; 2]);
            let pixels = draw(&warm);
            let expected = draw(&plain);
            let changed = pixels.iter().zip(&expected).filter(|(a, b)| a != b).count();
            assert_eq!(
                changed, 0,
                "{label}, angle={angle}, scale={scale}, offset={offset}"
            );
            if i == 1 {
                assert!(pixels == first);
            } else if gpu {
                assert!(pixels != first);
            }
        }
        assert!(first == draw(&initial));
    }
}

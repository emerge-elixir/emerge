//! Same public-wire fixtures for correctness and release timings. Vary the
//! aperture independently of the document length; leave a gap via passive rows.
use super::*;

fn document(n: u64, visible: u64) -> Bytes {
    let rows = (0..n).map(|i| 3 * i + 2).collect::<Vec<_>>();
    let root = block(&[px(1, 320.), px(2, (4 * visible) as f64), vec![7, 1]]);
    upload(
        &std::iter::once(node(1, 3, root, &rows))
            .chain(rows.iter().enumerate().map(|(i, &id)| {
                let a = block(&[
                    px(1, if i % 2 == 0 { 180. } else { 160. }),
                    px(2, if i % 2 == 0 { 3. } else { 5. }),
                    vec![40, u8::from(i % 37 != 13)],
                ]);
                node(id, 1, a, &[])
            }))
            .collect::<Vec<_>>(),
    )
}

fn frame(t: &mut Tree, visible: u64) -> Scene {
    t.refresh(320., (4 * visible) as f32, 1.).unwrap();
    t.seal().unwrap()
}

#[test]
fn large_selected_intervals_match_exhaustive_after_jumps_and_reorder() {
    let bytes = document(1024, 128);
    let mut oracle = Tree::default();
    oracle.layers.scroll.exhaustive = true;
    oracle.upload(&bytes).unwrap();
    let mut live = Tree::for_session(0);
    let mut publisher = Publisher::new(0);
    publisher.apply(&bytes, 1.).unwrap().install(&mut live);
    let mut detached = Tree::with_headroom(0);
    detached.upload(&bytes).unwrap();
    let sample = |s: &Scene| {
        (0..512)
            .flat_map(|y| {
                [0., 160., 161., 180., 190.].map(move |x| {
                    s.hits
                        .listener_at(s.viewport, x, y as f32)
                        .map(|v| (v.id, v.local))
                })
            })
            .collect::<Vec<_>>()
    };
    let pins = [0., 513.25, 1177.5, 3088., 0.]
        .into_iter()
        .enumerate()
        .map(|(i, pos)| {
            if i == 4 {
                let edit = order(
                    1,
                    3,
                    &(0..1024).rev().map(|j| 3 * j + 2).collect::<Vec<_>>(),
                );
                publisher.apply(&edit, 1.).unwrap().install(&mut live);
                detached.patch(&edit).unwrap();
                oracle.patch(&edit).unwrap();
            }
            if i > 0 {
                for t in [&mut live, &mut detached, &mut oracle] {
                    recordings::move_to(t, 1, pos, i as u64);
                }
            }
            let expected = frame(&mut oracle, 128);
            let hits = sample(&expected);
            assert_eq!(sample(&frame(&mut detached, 128)), hits);
            paint::MEMBER_WRITES.set(0);
            paint::ROW_HIT_READS.set(0);
            let actual = frame(&mut live, 128);
            let port = live.elements.ids[&1];
            assert!(live.layers.parts.compact());
            assert!(live.layers.scroll.recorded(port).unwrap().seeks_rows());
            assert!((120..=130).contains(&paint::MEMBER_WRITES.get()));
            // Two aperture seeks and two passes over the candidates, not 1024 rows.
            assert!(paint::ROW_HIT_READS.get() <= 2 * (12 + 172));
            assert!(actual.rasterize().unwrap() == expected.rasterize().unwrap());
            (actual, hits)
        })
        .collect::<Vec<_>>();
    for (pin, expected) in pins {
        assert_eq!(sample(&pin), expected);
    }
}

#[test]
fn signed_gaps_keep_the_frontmost_hit_across_scroll_and_order_changes() {
    let rows = (2..=161).collect::<Vec<_>>();
    let attrs = |gap| block(&[px(1, 320.), px(2, 128.), vec![7, 1], number(4, gap)]);
    let doc = |gap| {
        upload(
            &std::iter::once(node(1, 3, attrs(gap), &rows))
                .chain(rows.iter().map(|&id| {
                    node(
                        id,
                        1,
                        block(&[px(1, 160.), px(2, 8.), vec![40, 1], color([id as u8, 0, 0])]),
                        &[],
                    )
                }))
                .collect::<Vec<_>>(),
        )
    };
    let sample = |s: &Scene| {
        (0..128)
            .map(|y| {
                s.hits
                    .listener_at(s.viewport, 4., y as f32 + 0.25)
                    .map(|v| (v.id, v.local))
            })
            .collect::<Vec<_>>()
    };
    for headroom in [0, 80] {
        let mut live = Tree::for_session(headroom);
        let mut publisher = Publisher::new(headroom);
        let mut detached = Tree::with_headroom(headroom);
        let pins = [(0., 0.), (-6., 0.5), (-8., 0.), (-9., 0.), (-5., 1.)]
            .into_iter()
            .enumerate()
            .map(|(i, (gap, pos))| {
                let bytes = doc(gap);
                let edit = if i == 0 {
                    bytes.clone()
                } else {
                    set(1, 3, attrs(gap))
                };
                publisher.apply(&edit, 1.).unwrap().install(&mut live);
                if i == 0 {
                    detached.upload(&edit).unwrap();
                } else {
                    detached.patch(&edit).unwrap();
                }
                let mut oracle = Tree::default();
                oracle.layers.scroll.exhaustive = true;
                oracle.upload(&bytes).unwrap();
                for t in [&mut live, &mut detached, &mut oracle] {
                    t.refresh(320., 128., 1.).unwrap();
                    set_input(t, 1, [0., pos], i as u64 + 1, None);
                }
                let expected = frame(&mut oracle, 32);
                let hits = sample(&expected);
                let pixels = expected.rasterize().unwrap();
                let actual = frame(&mut live, 32);
                let copy = frame(&mut detached, 32);
                for s in [&actual, &copy] {
                    assert_eq!(sample(s), hits);
                    assert!(s.rasterize().unwrap() == pixels);
                }
                let (id, local_y) = [(2, 0.25), (51, 1.25), (161, 0.25), (9, 7.25), (121, 0.25)][i];
                assert_eq!(hits[0], Some((id, [4., local_y])));
                (actual, hits, pixels)
            })
            .collect::<Vec<_>>();
        for (s, hits, pixels) in pins {
            assert_eq!(sample(&s), hits);
            assert!(s.rasterize().unwrap() == pixels);
        }
    }
}

#[test]
#[ignore = "release-only paired measurement, not a timing assertion"]
fn profile_window_lookup() {
    use std::hint::black_box;
    let time = |iterations: u32, f: &mut dyn FnMut()| {
        f();
        let start = Instant::now();
        for _ in 0..iterations {
            f();
        }
        start.elapsed().as_nanos() as f64 / f64::from(iterations)
    };
    for (n, visible) in [
        (256, 6),
        (256, 32),
        (256, 64),
        (256, 128),
        (20_000, 6),
        (20_000, 512),
    ] {
        let bytes = document(n, visible);
        let mut t = Tree::for_session(80);
        let mut writer = Publisher::new(80);
        writer.apply(&bytes, 1.).unwrap().install(&mut t);
        let s = frame(&mut t, visible);
        let key = s.hits.listener_at(s.viewport, 1., 1.).unwrap().key;
        let [front, middle, back, gap, side] = [
            (1., 4. * visible as f32 - 1.),
            (1., 2. * visible as f32),
            (1., 1.),
            (1., 54.),
            (200., 1.),
        ]
        .map(|(x, y)| {
            time(10_000, &mut || {
                black_box(s.hits.listener_at(s.viewport, black_box(x), black_box(y)));
            })
        });
        let capture = time(10_000, &mut || {
            black_box(s.hits.captured(black_box(key), -3., 12.));
        });
        let mut serial = 0;
        let jump = time(40, &mut || {
            serial += 1;
            recordings::move_to(&mut t, 1, if serial % 2 == 1 { 400.25 } else { 0. }, serial);
            black_box(frame(&mut t, visible));
        });
        eprintln!(
            "WINDOW {n} {visible} {front:.2} {middle:.2} {back:.2} {gap:.2} {side:.2} {capture:.2} {jump:.2} {}",
            size_of::<paint::Window>()
        );
    }
}

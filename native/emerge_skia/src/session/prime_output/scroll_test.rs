//! Compare the actual exports after a separate device acquires them. No
//! producer readbacks, intermediate flushes or assumptions about tiled rows.
use super::residency::Port;
use super::{Producer, device::Device, export::Export};
use crate::tree::{GeometryPainter, Scene, port_edits, port_frames};

pub(in crate::session) const SIZE: (u32, u32) = (584, 506);

fn producers<'a>(
    path: &'a str,
    tiled: u64,
    size: (u32, u32),
) -> impl Iterator<Item = (&'static str, u64, Producer)> + 'a {
    [
        ("vulkan", tiled),
        ("vulkan", 0),
        #[cfg(feature = "opengl")]
        ("opengl", 0),
    ]
    .into_iter()
    .map(move |(api, layout)| {
        let producer = match api {
            #[cfg(feature = "opengl")]
            "opengl" => {
                let stats = crate::session::stats::Collector::new(false, false, None);
                Producer::Gl(Box::new(
                    super::gl::Producer::new(&stats, path, size, false).unwrap(),
                ))
            }
            _ => Producer::Vk(Box::new(
                Device::probe(Some(path), size, false, None, |m| m == layout)
                    .unwrap()
                    .unwrap()
                    .0,
            )),
        };
        (api, layout, producer)
    })
}

pub(in crate::session) fn panels(
    path: &str,
    tiled: u64,
    mut read: impl FnMut(&Export, u64) -> Vec<u8>,
) {
    let size = (1200, 960);
    let load = |name: &str| std::fs::read(format!("../../bench/renderer/{name}")).unwrap();
    for (api, layout, mut producer) in producers(path, tiled, size) {
        let mut direct = GeometryPainter::default();
        let mut pinned = None;
        for (case, limit) in [
            ("counter", usize::MAX),
            ("counter", 4_128_767),
            ("burst", usize::MAX),
            ("batch", usize::MAX),
            ("label", usize::MAX),
            ("fade", usize::MAX),
            ("translate", usize::MAX),
            ("changing", usize::MAX),
            ("rectangle", usize::MAX),
        ] {
            let mut painter = GeometryPainter::default();
            let mut tree = crate::tree::Tree::for_session(0);
            let mut port = Port::new(&producer, size, limit);
            if case == "batch" {
                port.select_arm(Some("batch"));
            }
            let full = load(if case == "rectangle" {
                "solid.emrg"
            } else {
                "panel.emrg"
            });
            let burst = matches!(case, "burst" | "batch");
            let cases: &[&str] = if burst {
                &["counter", "label"]
            } else {
                &[case]
            };
            let updates = cases
                .iter()
                .flat_map(|name| {
                    [
                        load(&format!("{name}.patch")),
                        load(&format!("{name}.undo")),
                    ]
                })
                .collect::<Vec<_>>();
            let warm = case == "counter" && limit == usize::MAX;
            let n = if warm {
                64
            } else if burst {
                4
            } else {
                8
            };
            for (i, update) in std::iter::once(&full)
                .chain(updates.iter().cycle().take(n))
                .enumerate()
            {
                tree.patch(update).unwrap();
                tree.refresh(1200., 960., 1.).unwrap();
                let scene = tree.seal().unwrap();
                let reference = producer
                    .draw(false, |s| direct.record(s.canvas(), &scene))
                    .unwrap();
                let output = port
                    .draw(&mut producer, false, &mut painter, &scene)
                    .unwrap();
                let expected = read(&reference, layout);
                assert_eq!(expected.len(), 1200 * 960 * 4);
                assert!(
                    read(&output, layout) == expected,
                    "{api} {layout:#x} {case} {i}"
                );
                if (warm || burst) && i == 0 {
                    assert!(painter.combined >= 24, "cold panel didn't batch");
                }
                if warm && i == 2 {
                    pinned = Some((output, expected));
                }
            }
            let stats = port.cache.stats();
            eprintln!("{api} {layout:#x} {case} {limit} {stats:?}");
            assert_eq!(
                (stats.stores, stats.hits),
                if warm {
                    (1, 63)
                } else if case == "burst" {
                    (1, 1)
                } else {
                    (0, 0)
                }
            );
        }
        drop(producer);
        let (output, expected) = pinned.unwrap();
        assert!(read(&output, layout) == expected);
    }
}

pub(in crate::session) fn verify(
    path: &str,
    tiled: u64,
    mut read: impl FnMut(&Export, u64) -> Vec<u8>,
) {
    for (api, layout, mut producer) in producers(path, tiled, SIZE) {
        let mut painter = GeometryPainter::default();
        let mut direct = GeometryPainter::default();
        let mut pinned = None;
        let mut refreshed = None;
        let quota = crate::tree::storage::Quota::detached_inline();
        let mut check = |producer: &mut Producer,
                         port: &mut Port,
                         painter: &mut GeometryPainter,
                         trace: &dyn std::fmt::Debug,
                         i: usize,
                         scene: Scene| {
            let reference = producer
                .draw(false, |s| direct.record(s.canvas(), &scene))
                .unwrap();
            // Reference consumed the startup slot. On GL alternate a fresh
            // target and an idle discard before ordinary allocation.
            let grant = match producer {
                #[cfg(feature = "opengl")]
                Producer::Gl(gl) => super::ahead::exercise(gl, &quota, i.is_multiple_of(2)),
                Producer::Vk(_) => None::<crate::tree::storage::Grant>,
            };
            let export = port.draw(producer, false, painter, &scene).unwrap();
            let expected = read(&reference, layout);
            let actual = read(&export, layout);
            assert_eq!(expected.len(), SIZE.0 as usize * SIZE.1 as usize * 4);
            assert_eq!(actual.len(), expected.len());
            if let Some(j) = expected.iter().zip(&actual).position(|(a, b)| a != b) {
                let k = j & !3;
                panic!(
                    "{api} layout={layout:#x} trace={trace:?} frame={i} xy={:?} direct={:?} cache={:?} {:?}",
                    (j / 4 % 584, j / 4 / 584),
                    &expected[k..k + 4],
                    &actual[k..k + 4],
                    port.cache.stats()
                );
            }
            // Query only after external acquisition, without a flush.
            #[cfg(feature = "opengl")]
            let private = port.cache.private_texture();
            #[cfg(not(feature = "opengl"))]
            let private: Option<u32> = None;
            if pinned.is_none() && port.cache.stats().hits > 0 {
                pinned = Some((export, expected, grant));
            } else if refreshed.is_none() && port.cache.stats().stores > 1 && private.is_some() {
                refreshed = Some((export, expected, grant));
            }
            private
        };
        let mut batch = GeometryPainter::default();
        for (trace, _, frames) in port_frames() {
            let mut port = Port::new(&producer, SIZE, usize::MAX);
            port.select_arm(Some("batch"));
            for (i, scene) in frames.enumerate() {
                check(&mut producer, &mut port, &mut batch, &trace, i, scene);
            }
            let stats = port.cache.stats();
            assert_eq!((stats.candidates, stats.hits, stats.stores), (0, 0, 0));
        }
        assert!(batch.combined > 0);
        eprintln!(
            "{api} {layout:#x} batch-only combined runs {}",
            batch.combined
        );
        drop(batch);
        for limit in [usize::MAX, 917_504] {
            for (trace, reuse, frames) in port_frames() {
                let mut port = Port::new(&producer, SIZE, limit);
                let mut texture = None;
                for (i, scene) in frames.enumerate() {
                    let private = check(&mut producer, &mut port, &mut painter, &trace, i, scene);
                    // Every renewal must keep the original private texture.
                    if api == "opengl" && limit == 917_504 && reuse && i > 0 {
                        let id = private.unwrap();
                        assert_ne!(id, 0);
                        assert_eq!(*texture.get_or_insert(id), id);
                    } else {
                        assert!(private.is_none());
                    }
                    #[cfg(feature = "opengl")]
                    assert_eq!(
                        port.can_prepare(),
                        limit == usize::MAX && port.cache.resident()
                    );
                }
                eprintln!("{api} {layout:#x} trace={trace:?} limit={limit}");
                port.report();
                let stats = port.cache.stats();
                if reuse {
                    assert!(stats.hits > 100 && stats.stores > 0);
                    if limit != usize::MAX {
                        port.check_single(limit, api == "opengl");
                    }
                } else {
                    assert_eq!((stats.hits, stats.stores), (0, 0));
                }
            }
        }
        // Zero, one byte short, exactly one image (but not a replacement),
        // and full headroom including a forced pressure trim after a hit.
        for limit in [0, 327_679, 327_680, usize::MAX] {
            let mut port = Port::new(&producer, SIZE, limit);
            for (i, scene) in port_edits().enumerate() {
                let hits = port.cache.stats().hits;
                if limit == usize::MAX && i == 4 {
                    assert!(hits > 0);
                    port.pause();
                }
                check(&mut producer, &mut port, &mut painter, &limit, i, scene);
                if limit == 327_680 && i == 5 {
                    // The reversal must reuse the private GL refresh or the
                    // deferred anchor. The very next edit cannot use either.
                    if api == "opengl" {
                        port.assert_refreshed();
                    } else {
                        port.assert_deferred();
                    }
                    assert_eq!(port.cache.stats().hits, hits + 1);
                }
                if i % 6 == 0 || i == 4 && limit == usize::MAX {
                    assert_eq!(hits, port.cache.stats().hits, "frame {i}");
                }
            }
            port.check_edits(limit);
        }
        assert_eq!(direct.combined, 0);
        assert!(painter.combined > 0);
        eprintln!("{api} {layout:#x} combined runs {}", painter.combined);
        drop(producer);
        assert_eq!(refreshed.is_some(), api == "opengl");
        for (export, expected, _grant) in [Some(pinned.unwrap()), refreshed].into_iter().flatten() {
            assert!(read(&export, layout) == expected);
        }
        assert_eq!(quota.bytes().0, 0);
    }
}

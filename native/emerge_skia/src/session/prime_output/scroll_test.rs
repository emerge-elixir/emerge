//! Compare the actual exports after a separate device acquires them. No
//! producer readbacks, intermediate flushes or assumptions about tiled rows.
use super::{Producer, device::Device, export::Export};
use crate::tree::{GeometryPainter, PortCache, port_frames};

pub(in crate::session) const SIZE: (u32, u32) = (584, 506);

pub(in crate::session) fn verify(
    path: &str,
    tiled: u64,
    mut read: impl FnMut(&Export, u64) -> Vec<u8>,
) {
    for (api, layout) in [
        ("vulkan", tiled),
        ("vulkan", 0),
        #[cfg(feature = "opengl")]
        ("opengl", 0),
    ] {
        let mut producer = match api {
            #[cfg(feature = "opengl")]
            "opengl" => {
                let stats = crate::session::stats::Collector::new(false, false, None);
                Producer::Gl(Box::new(
                    super::gl::Producer::new(&stats, path, SIZE, false).unwrap(),
                ))
            }
            _ => Producer::Vk(Box::new(
                Device::probe(Some(path), SIZE, false, None, |m| m == layout)
                    .unwrap()
                    .unwrap()
                    .0,
            )),
        };
        let mut painter = GeometryPainter::default();
        let mut pinned = None;
        for (trace, reuse, frames) in port_frames() {
            let mut cache = PortCache::default();
            for (i, scene) in frames.enumerate() {
                let reference = producer
                    .draw(false, |s| painter.record(s.canvas(), &scene))
                    .unwrap();
                let export = producer
                    .draw(false, |s| painter.record_port(s, &scene, &mut cache))
                    .unwrap();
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
                        cache.stats()
                    );
                }
                if pinned.is_none() && cache.stats().hits > 0 {
                    pinned = Some((export, expected));
                }
            }
            eprintln!("{api} {layout:#x} trace={trace:?} {:?}", cache.stats());
            let stats = cache.stats();
            if reuse {
                assert!(stats.hits > 100 && stats.stores > 0);
            } else {
                assert_eq!((stats.hits, stats.stores), (0, 0));
            }
        }
        drop(producer);
        let (export, expected) = pinned.unwrap();
        assert!(read(&export, layout) == expected);
    }
}

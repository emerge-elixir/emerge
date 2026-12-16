//! Release controls for one automatic candidate; never mix the differential
//! replay or calibration samples into the end-to-end frame timings.
use super::*;
use paint::scroll_probe::{Cache, Mode, Transfer};
use std::{hint::black_box, time::Instant};

#[test]
#[ignore = "set CARDS_WIRE and run with the exclusive performance lock"]
fn cards_port_prices() {
    let mut t = cards();
    for (serial, dy) in [0., 30., 180., 270., 384.].into_iter().enumerate() {
        let scene = scroll_cards(&mut t, dy, serial as u64);
        let create = || Cache::new(Mode::Overlap(Transfer::Src), false);
        let warm = create();
        let direct = scene.rasterize().unwrap();
        assert!(direct == warm.raster(&scene));
        assert!(direct == warm.raster(&scene));
        let samples: [[_; 3]; 31] = std::array::from_fn(|r| {
            let mut cells = [0u128; 3];
            for i in 0..3 {
                let case = (i + r) % 3;
                let start = Instant::now();
                for _ in 0..16 {
                    black_box(match case {
                        0 => scene.rasterize().unwrap(),
                        1 => warm.raster(&scene),
                        _ => create().raster(&scene),
                    });
                }
                cells[case] = start.elapsed().as_nanos() / 16;
            }
            cells
        });
        let [commands, glyphs, _] = scene.packed_counts();
        for (round, [direct, hit, build]) in samples.into_iter().enumerate() {
            eprintln!("price,{dy},{commands},{glyphs},{round},{direct},{hit},{build}");
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Trace {
    Reverse,
    Advance,
    Sweep,
    Jumps,
    Cheap,
    Churn,
}
const TRACES: [Trace; 6] = [
    Trace::Reverse,
    Trace::Advance,
    Trace::Sweep,
    Trace::Jumps,
    Trace::Cheap,
    Trace::Churn,
];
impl Trace {
    fn tree(self) -> Tree {
        match self {
            Self::Cheap => listing(Some(BG), false),
            Self::Churn => listing(Some(BG), true),
            _ => cards(),
        }
    }
    fn offset(self, i: usize) -> usize {
        if i == 0 {
            0
        } else {
            match self {
                Self::Reverse => 30 + (i - 1) % 2,
                Self::Advance => 3 * i,
                Self::Sweep => 195 + 11 * (64 - i.abs_diff(64)),
                Self::Jumps => 15 + 600 * (i % 2),
                Self::Cheap | Self::Churn => 5 + (i % 2),
            }
        }
    }
    fn step(self, t: &mut Tree, serial: u64, i: usize) -> Scene {
        let dy = self.offset(i) as f64;
        match self {
            Self::Churn => {
                let label = if i.is_multiple_of(2) {
                    "changing row abcdefghij"
                } else {
                    "changing row 0123456789"
                };
                t.patch(&set(15, 5, text(label))).unwrap();
                frame(t, dy, serial)
            }
            Self::Cheap => frame(t, dy, serial),
            _ => scroll_cards(t, dy, serial),
        }
    }
    fn expects_hits(self) -> bool {
        matches!(self, Self::Reverse | Self::Advance | Self::Sweep)
    }
}
// Use the same input offsets on the hardware producer, including mount.
#[cfg(all(feature = "wayland", feature = "vulkan"))]
pub(crate) fn port_frames()
-> impl Iterator<Item = (impl std::fmt::Debug, bool, impl Iterator<Item = Scene>)> {
    let port = std::env::var("PORT_ID").map_or(17, |id| id.parse().unwrap());
    [Trace::Reverse, Trace::Advance, Trace::Sweep, Trace::Jumps]
        .into_iter()
        .map(move |trace| {
            let mut t = cards();
            let frames = (0..=128).map(move |i| {
                if i > 0 {
                    move_to(&mut t, port, trace.offset(i) as f64, i as u64);
                }
                t.layout(584., 506., 1.).unwrap();
                assert!(t.collect_if_available());
                t.seal().unwrap()
            });
            (trace, trace.expects_hits(), frames)
        })
}

#[test]
#[ignore = "set CARDS_WIRE to a Cards source view full upload"]
fn cards_port_sequences() {
    for trace in TRACES {
        let mut t = trace.tree();
        let mut c = PortCache::default();
        drop(trace.step(&mut t, 0, 0));
        for i in 1..=128 {
            let s = trace.step(&mut t, i as u64, i);
            let p = c.raster(&s).unwrap();
            let direct = s.rasterize().unwrap();
            if let Some(j) = p.iter().zip(&direct).position(|(a, b)| a != b) {
                panic!("trace={trace:?} i={i} byte {j} {:?}", c.stats());
            }
        }
        eprintln!("{trace:?} {:?}", c.stats());
        assert_eq!(trace.expects_hits(), c.stats().hits > 0);
        assert_eq!(trace.expects_hits(), c.stats().stores > 0);
    }
}
#[test]
#[ignore = "set CARDS_WIRE to a Cards source view full upload"]
fn cards_port_pixel_sweep() {
    let mut t = cards();
    let mut c = PortCache::default();
    drop(scroll_cards(&mut t, 0., 0));
    let max = t.layers.scroll.view(t.elements.ids[&17]).range[1].floor() as u64;
    for i in 1..=max {
        let s = scroll_cards(&mut t, i as f64, i);
        let p = c.raster(&s).unwrap();
        let direct = s.rasterize().unwrap();
        if let Some(j) = p.iter().zip(&direct).position(|(a, b)| a != b) {
            panic!(
                "offset={i} xy={:?} {:?}",
                (j / 4 % 584, j / 4 / 584),
                c.stats()
            );
        }
    }
    eprintln!("sweep {max} {:?}", c.stats());
    assert!(c.stats().hits > 0);
}

#[test]
#[ignore = "set CARDS_WIRE and run with the exclusive performance lock"]
fn cards_port_cost() {
    for trace in TRACES {
        let mut t = trace.tree();
        let mut serial = 0;
        for round in 0..=31 {
            for enabled in [round % 2 == 0, round % 2 != 0] {
                drop(trace.step(&mut t, serial, 0));
                let mut c = PortCache::default();
                let mut ns: [u128; 128] = std::array::from_fn(|i| {
                    serial += 1;
                    let start = Instant::now();
                    {
                        let scene = trace.step(&mut t, serial, i + 1);
                        let pixels = if enabled {
                            c.raster(&scene)
                        } else {
                            scene.rasterize()
                        };
                        black_box(pixels.unwrap());
                    }
                    start.elapsed().as_nanos()
                });
                serial += 1;
                if round == 0 {
                    continue;
                }
                let stats = c.stats();
                assert_eq!(stats.hits > 0, enabled && trace.expects_hits());
                assert_eq!(stats.stores > 0, enabled && trace.expects_hits());
                ns.sort_unstable();
                let late = ns.iter().filter(|&&n| n * 240 > 1_000_000_000).count();
                eprintln!(
                    "port,{trace:?},{round},{enabled},{},{},{},{late},{},{},{},{},{}",
                    ns.iter().sum::<u128>() / 128,
                    ns[63],
                    ns[121],
                    stats.candidates,
                    stats.hits,
                    stats.stores,
                    stats.reused,
                    stats.peak
                );
            }
        }
    }
}

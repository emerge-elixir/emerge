use super::*;
use paint::{
    layer_probe::visible::Counts,
    scroll_probe::{Cache, Mode, Transfer},
};
use scrolling::{recordings::move_to, set_input, visibility::list};

pub(super) fn cards() -> Tree {
    let input = std::fs::read(std::env::var_os("CARDS_WIRE").unwrap()).unwrap();
    let mut t = Tree::for_session(80);
    Publisher::new(80)
        .apply(&input, 1.)
        .unwrap()
        .install(&mut t);
    t
}
pub(super) fn scroll_cards(t: &mut Tree, dy: f64, serial: u64) -> Scene {
    if serial != 0 {
        move_to(t, 17, dy, serial);
    }
    t.layout(584., 506., 1.).unwrap();
    assert!(t.collect_if_available());
    t.seal().unwrap()
}

#[test]
#[ignore = "set CARDS_WIRE to a Cards source view full upload"]
fn cards_visible_work() {
    let mut t = cards();
    let mut trace = LayerCache::visible();
    let mut prior = None;
    for (serial, dy) in [0., 30., 31., 180., 181., 30.].into_iter().enumerate() {
        let scene = scroll_cards(&mut t, dy, serial as u64);
        if let Some(old) = prior.replace(scene.clone()) {
            assert!(!scene.same_drawing(&old));
        }
        let before = counts(&trace);
        let c = check(&mut trace, &scene);
        eprintln!(
            "offset={dy} packed={:?} recorded={:?} cumulative={c:?}",
            scene.packed_counts(),
            t.output.recorded()
        );
        if dy == 31. || dy == 181. {
            assert_eq!(t.output.recorded(), [0; 2]);
            assert_eq!(t.output.assembly(), (0, [0; 3]));
            assert!(!t.layers.trace.iter().any(|(pass, _, _)| *pass == Compose));
            assert!(c.moved > before.moved);
        }
    }
}

const MODES: [Mode; 6] = [
    Mode::Overlap(Transfer::Blend),
    Mode::Strips(Transfer::Blend),
    Mode::Overlap(Transfer::Src),
    Mode::Strips(Transfer::Src),
    Mode::Overlap(Transfer::Copy),
    Mode::Strips(Transfer::Copy),
];
fn verify_scroll(s: &Scene, caches: &[Cache], dy: f64) {
    let direct = s.rasterize().unwrap();
    for (i, c) in caches.iter().enumerate() {
        let pixels = c.raster(s);
        if let Some(pos) = direct.iter().zip(&pixels).position(|(a, b)| a != b) {
            let j = pos & !3;
            let w = s.viewport.width as usize;
            panic!(
                "mode={i} offset={dy} at ({},{}) direct={:?} cache={:?}",
                j / 4 % w,
                j / 4 / w,
                &direct[j..j + 4],
                &pixels[j..j + 4]
            );
        }
    }
}
fn offset(moving: bool, i: usize) -> f64 {
    if moving {
        (3 * (i + 1)) as f64
    } else {
        (30 + i % 2) as f64
    }
}

#[test]
#[ignore = "set CARDS_WIRE to a Cards source view full upload"]
fn cards_overlap() {
    let mut t = cards();
    let mut serial = 0;
    for steps in [
        vec![0., 30., 31., 180., 181., 30.],
        (0..128).map(|i| offset(false, i)).collect(),
        (0..128).map(|i| offset(true, i)).collect(),
    ] {
        let caches = MODES.map(|m| Cache::new(m, true));
        let mut auto = PortCache::default();
        if serial != 0 {
            drop(scroll_cards(&mut t, 0., serial));
            serial += 1;
        }
        let total = steps.len() * 560 * 398;
        for dy in steps {
            let s = scroll_cards(&mut t, dy, serial);
            serial += 1;
            verify_scroll(&s, &caches, dy);
            let pixels = auto.raster(&s).unwrap();
            assert!(s.rasterize().unwrap() == pixels, "offset={dy}");
        }
        assert!(auto.stats().hits > 0);
        eprintln!("auto {:?}", auto.stats());
        for (cache, height) in caches.iter().zip([398, 64].into_iter().cycle()) {
            let stats = cache.stats();
            assert!(stats.hits > 0 && stats.stores > 0);
            assert_eq!(
                stats.reused + stats.direct + stats.stores * 560 * height,
                total
            );
            eprintln!("{stats:?}");
        }
    }
}

#[test]
#[ignore = "set CARDS_WIRE and run with the exclusive performance lock"]
fn cards_scroll_cost() {
    use std::{hint::black_box, time::Instant};
    let mut t = cards();
    let mut serial = 0;
    for moving in [false, true] {
        let mut modes = std::iter::once(None)
            .chain(MODES.map(Some))
            .collect::<Vec<_>>();
        for round in 0..=31 {
            for &mode in &modes {
                drop(scroll_cards(&mut t, 0., serial));
                let cache = mode.map(|m| Cache::new(m, false));
                let mut ns: [u128; 128] = std::array::from_fn(|i| {
                    let dy = offset(moving, i);
                    serial += 1;
                    let start = Instant::now();
                    {
                        let s = scroll_cards(&mut t, dy, serial);
                        let pixels = match &cache {
                            Some(c) => c.raster(&s),
                            None => s.rasterize().unwrap(),
                        };
                        black_box(pixels);
                    }
                    start.elapsed().as_nanos()
                });
                serial += 1;
                if round == 0 {
                    continue;
                }
                let late = ns.iter().filter(|&&n| n * 240 > 1_000_000_000).count();
                ns.sort_unstable();
                let stats = cache.as_ref().map(Cache::stats).unwrap_or_default();
                assert!(mode.is_none() || stats.hits > 0);
                eprintln!(
                    "sample,{moving},{round},{mode:?},{},{},{},{late},{},{},{},{},{}",
                    ns.iter().sum::<u128>() / 128,
                    ns[63],
                    ns[121],
                    stats.hits,
                    stats.stores,
                    stats.direct,
                    stats.reused,
                    stats.peak
                );
            }
            modes.rotate_left(1);
        }
    }
}

#[test]
fn scroll_rows_and_overlap_match_the_selected_list() {
    let mut t = document(100, false, false);
    let caches = std::iter::once(Mode::Rows)
        .chain(MODES)
        .map(|m| Cache::new(m, true))
        .collect::<Vec<_>>();
    let s = install(&mut t, false);
    verify_scroll(&s, &caches, 0.);
    for (i, dy) in [30., 31., 180., 181., 30.].into_iter().enumerate() {
        let s = pan(&mut t, false, dy, i as u64 + 1);
        verify_scroll(&s, &caches, dy);
    }
    for cache in &caches {
        assert!(cache.stats().hits > 0);
    }
    let before = caches[1].stats();
    t.patch(&set(
        12,
        4,
        block(&[px(1, 100.), px(2, 20.), color([99, 20, 30]), vec![40, 1]]),
    ))
    .unwrap();
    let s = install(&mut t, false);
    verify_scroll(&s, &caches, 30.);
    assert_eq!(caches[1].stats().stores, before.stores + 1);
}

#[test]
#[ignore = "sweep 20k rows with three forced raster controls"]
fn scroll_storage_sweep() {
    let mut t = document(20_000, false, false);
    let caches = [
        Cache::new(Mode::Rows, true),
        Cache::new(Mode::Overlap(Transfer::Copy), true),
        Cache::new(Mode::Strips(Transfer::Copy), true),
    ];
    let mut plateau = None;
    for i in 0..5000 {
        let dy = (i * 80) as f64;
        let s = if i == 0 {
            install(&mut t, false)
        } else {
            pan(&mut t, false, dy, i)
        };
        verify_scroll(&s, &caches, dy);
        if i == 512 {
            plateau = Some(caches.each_ref().map(|c| c.stats().peak));
        }
    }
    for (c, bytes) in caches.iter().zip(plateau.unwrap()) {
        let stats = c.stats();
        assert_eq!(stats.peak, bytes);
        assert!(bytes > 0 && bytes <= 2 << 20);
        assert_eq!(stats.hits, 0);
        eprintln!("{stats:?}");
    }
}

// Time input through fresh CPU pixels, not presentation. The evidence
// window stays warm, but every frame moves ink and redraws the target.
#[test]
#[ignore = "set CARDS_WIRE and run with the exclusive performance lock"]
fn cards_trace_cost() {
    use std::{hint::black_box, time::Instant};
    let mut t = cards();
    let mut trace = LayerCache::visible();
    let mut serial = 0;
    check(&mut trace, &scroll_cards(&mut t, 0., 0));
    let mut frame = |observe| {
        serial += 1;
        let dy = if serial % 2 == 1 { 30. } else { 31. };
        let scene = scroll_cards(&mut t, dy, serial);
        let pixels = if observe {
            trace.raster(&scene)
        } else {
            scene.rasterize()
        };
        black_box(pixels.unwrap());
    };
    for i in 0..32 {
        frame(i < 16);
    }
    for pair in 1..=31 {
        for observe in [pair % 2 == 0, pair % 2 != 0] {
            let mut nanos: [u128; 128] = std::array::from_fn(|_| {
                let start = Instant::now();
                frame(observe);
                start.elapsed().as_nanos()
            });
            nanos.sort_unstable();
            eprintln!(
                "sample,{pair},{observe},{},{},{}",
                nanos.iter().sum::<u128>() / 128,
                nanos[63],
                nanos[121]
            );
        }
    }
    assert_eq!(counts(&trace).frames, 1 + 16 + 31 * 128);
}

#[test]
fn nested_changes_reset_only_the_affected_bodies() {
    let mut t = Tree::for_session(0);
    let rows = (10..30).step_by(2).collect::<Vec<_>>();
    let bytes = upload(
        &std::iter::once(node(
            1,
            3,
            block(&[px(1, 100.), px(2, 80.), vec![7, 1]]),
            &rows,
        ))
        .chain(rows.iter().flat_map(|&id| {
            [
                node(
                    id,
                    4,
                    block(&[px(1, 80.), px(2, 20.), color([1, 2, 3])]),
                    &[id + 1],
                ),
                node(id + 1, 5, text("abc"), &[]),
            ]
        }))
        .collect::<Vec<_>>(),
    );
    t.upload(&bytes).unwrap();
    let mut trace = LayerCache::visible();
    check(&mut trace, &install(&mut t, false));
    let a = check(&mut trace, &pan(&mut t, false, 5., 1));
    let b = check(&mut trace, &pan(&mut t, false, 6., 2));
    assert_eq!(b.reuse - a.reuse, 10);
    // Three stable parent regions each cover one fill and one text body.
    // Never charge their glyphs or composites again for the nested children.
    let (x, y) = (a.highest[0], b.highest[0]);
    assert_eq!(
        (
            y.bodies - x.bodies,
            y.commands - x.commands,
            y.glyphs - x.glyphs
        ),
        (3, 6, 9)
    );
    t.patch(&set(15, 5, text("xyz"))).unwrap();
    let c = check(&mut trace, &install(&mut t, false));
    assert_eq!(
        (
            c.own_changed - b.own_changed,
            c.rebuilt - b.rebuilt,
            c.reuse - b.reuse
        ),
        (1, 1, 8)
    );
    assert_eq!(c.highest[0].bodies - b.highest[0].bodies, 4);
}

fn document(n: u64, horizontal: bool, wrapped: bool) -> Tree {
    let mut t = Tree::for_session(0);
    t.upload(&list(n, horizontal, wrapped, false)).unwrap();
    t
}
fn install(t: &mut Tree, horizontal: bool) -> Scene {
    let (w, h) = if horizontal { (80., 100.) } else { (100., 80.) };
    t.layout(w, h, 1.).unwrap();
    assert!(t.collect_if_available());
    t.seal().unwrap()
}
fn pan(t: &mut Tree, horizontal: bool, offset: f64, serial: u64) -> Scene {
    let axis = usize::from(!horizontal);
    let mut pos = [0.; 2];
    pos[axis] = offset / f64::from(t.layers.scroll.view(t.elements.ids[&1]).range[axis]);
    assert!(set_input(t, 1, pos, serial, None));
    install(t, horizontal)
}
fn counts(cache: &LayerCache) -> Counts {
    cache.visible.as_ref().unwrap().borrow().totals
}
fn check(cache: &mut LayerCache, s: &Scene) -> Counts {
    assert!(cache.raster(s).unwrap() == s.rasterize().unwrap());
    counts(cache)
}

#[test]
fn warm_pans_count_only_selected_programs_once_without_repacking() {
    for (horizontal, wrapped) in [(false, false), (true, false), (false, true)] {
        let mut t = document(100, horizontal, wrapped);
        let mut trace = LayerCache::visible();
        let first = install(&mut t, horizontal);
        let cold = check(&mut trace, &first);
        assert_eq!((cold.frames, cold.cold, cold.reuse), (1, 4, 0));
        let a = pan(&mut t, horizontal, 30., 1);
        let at30 = check(&mut trace, &a);
        assert_eq!((at30.cold, at30.reuse, at30.moved), (6, 3, 3));
        let b = pan(&mut t, horizontal, 31., 2);
        assert!(!b.same_drawing(&a));
        assert!(std::sync::Arc::ptr_eq(&a.drawing, &b.drawing));
        assert_eq!(t.output.recorded(), [0; 2]);
        assert_eq!(t.output.assembly(), (0, [0; 3]));
        assert!(!t.layers.trace.iter().any(|(pass, _, _)| *pass == Compose));
        let at31 = check(&mut trace, &b);
        assert_eq!(
            (at31.frames, at31.cold, at31.reuse, at31.moved),
            (3, 6, 8, 8)
        );
        assert_eq!(at31.exposure_changed - at30.exposure_changed, 2);
        let work = at31.highest[0];
        assert_eq!(work.bodies - at30.highest[0].bodies, 3);
        assert_eq!(work.cropped, work.bodies);
        assert_eq!(at31.highest[2].bodies, 0);
        assert_eq!(check(&mut trace, &b), at31);
        assert_eq!(check(&mut trace, &first), at31);
        drop((first, a, b));
        let jump = check(&mut trace, &pan(&mut t, horizontal, 180., 3));
        assert_eq!((jump.cold, jump.reuse), (10, 8));
        let edge = check(&mut trace, &pan(&mut t, horizontal, 181., 4));
        assert_eq!((edge.cold, edge.reuse), (11, 12));
        let back = check(&mut trace, &pan(&mut t, horizontal, 30., 5));
        assert_eq!((back.cold, back.reuse), (11, 17));
        assert_eq!(back.frames, 6);
        assert_eq!(trace.stats.stores, 0);
    }
}

#[test]
fn fractional_pan_resets_region_age_even_if_the_program_is_unchanged() {
    let mut t = document(100, false, false);
    let mut cache = LayerCache::visible();
    check(&mut cache, &install(&mut t, false));
    let a = check(&mut cache, &pan(&mut t, false, 5., 1));
    let b = check(&mut cache, &pan(&mut t, false, 5.5, 2));
    assert_eq!(b.reuse - a.reuse, 5);
    assert_eq!(b.phase_changed - a.phase_changed, 5);
    assert_eq!(b.highest, a.highest);
    let c = check(&mut cache, &pan(&mut t, false, 6.5, 3));
    assert_eq!(c.highest[0].bodies - b.highest[0].bodies, 3);
    assert_eq!(c.highest[1], b.highest[1]);
}

#[test]
#[ignore = "sweep 20k rows with direct pixel comparison"]
fn visible_sweep() {
    let mut t = document(20_000, false, false);
    let mut cache = LayerCache::visible();
    check(&mut cache, &install(&mut t, false));
    for i in 1..=4_999 {
        let s = pan(&mut t, false, (i * 80) as f64, i);
        check(&mut cache, &s);
    }
    let n = counts(&cache);
    eprintln!("sweep {n:?}");
    assert_eq!(n.frames, 5000);
    assert_eq!(n.cold, 20_000);
    assert_eq!(n.reuse, 0);
    assert_eq!(n.dropped, 0);
    assert_eq!(n.expired, 20_000 - 512);
    assert_eq!(n.evicted, 0);
}

#[test]
fn hidden_edits_reset_on_exposure_and_hit_changes_never_age_evidence() {
    let mut t = document(100, false, false);
    let mut trace = LayerCache::visible();
    let initial = install(&mut t, false);
    let cold = check(&mut trace, &initial);
    let edit = |color_value| {
        set(
            11,
            4,
            block(&[
                px(1, 100.),
                px(2, 20.),
                color([color_value, 20, 30]),
                vec![40, 0],
            ]),
        )
    };
    t.patch(&edit(11)).unwrap();
    let passive = install(&mut t, false);
    assert!(passive.same_drawing(&initial));
    assert_eq!(check(&mut trace, &passive), cold);
    assert!(initial.hits.target_at(initial.viewport, 10., 25.).is_some());
    assert_ne!(
        passive
            .hits
            .target_at(passive.viewport, 10., 25.)
            .map(|h| h.1),
        Some(11)
    );
    check(&mut trace, &pan(&mut t, false, 180., 1));
    t.patch(&edit(99)).unwrap();
    let before = check(&mut trace, &install(&mut t, false));
    assert_eq!(before.own_changed, 0);
    let back = check(&mut trace, &pan(&mut t, false, 0., 2));
    assert_eq!(back.own_changed, 1);
    assert_eq!(back.reuse - before.reuse, 3);
}

#[test]
fn coalesced_edits_and_replacement_workspaces_do_not_inherit_opportunities() {
    let mut t = document(100, false, false);
    let mut cache = LayerCache::visible();
    let cold = check(&mut cache, &install(&mut t, false));
    for i in 1..=10 {
        drop(pan(&mut t, false, i as f64, i));
    }
    let drawn = check(&mut cache, &install(&mut t, false));
    assert_eq!((drawn.frames, drawn.reuse), (2, 4));
    assert_eq!(drawn.cold, cold.cold + 1);
    let mut new = document(100, false, false);
    let replaced = check(&mut cache, &install(&mut new, false));
    assert_eq!((replaced.frames, replaced.reuse, replaced.cold), (3, 4, 9));
}

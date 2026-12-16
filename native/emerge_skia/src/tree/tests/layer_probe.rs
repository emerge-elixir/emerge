use super::*;
use paint::layer_probe::{Counts, LayerCache};
#[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
mod panel;
pub(super) mod port;
mod visible;

fn fixture() -> Tree {
    let mut t = Tree::for_session(0);
    t.upload(&upload(&[
        node(1, 1, block(&[px(1, 240.), px(2, 80.)]), &[2, 4]),
        node(2, 4, block(&[px(1, 40.), px(2, 32.)]), &[3]),
        node(3, 5, text("00"), &[]),
        node(4, 3, block(&[px(1, 160.), px(2, 64.)]), &[5, 6]),
        node(5, 5, text("Panel title"), &[]),
        node(6, 5, text("Panel body"), &[]),
    ]))
    .unwrap();
    t.output.probe.ordinal = Some(1);
    t.output.probe.watch([1, 3, 4].map(|id| {
        let k = t.elements.ids[&id];
        Attachment(k, t.elements.slots[k].attachment)
    }));
    t
}
fn frame(t: &mut Tree) -> Scene {
    t.refresh(240., 80., 1.).unwrap();
    t.seal().unwrap()
}

#[test]
fn changed_clock_clean_panel_and_equal_compose_stop() {
    let mut t = fixture();
    let mut cache = LayerCache::trace();
    let mut last = frame(&mut t);
    assert_eq!(t.output.probe.counts(), [Counts::default(); 3]);
    cache.raster(&last).unwrap();
    for value in ["01", "02", "03"] {
        t.patch(&set(3, 5, text(value))).unwrap();
        let next = frame(&mut t);
        assert!(!next.same_drawing(&last));
        assert!(cache.raster(&next).unwrap() == next.rasterize().unwrap());
        last = next;
    }
    let changed = Counts {
        updates: 3,
        stops: 0,
    };
    assert_eq!(
        t.output.probe.counts(),
        [changed, changed, Counts::default()]
    );
    assert_eq!((cache.stats.opportunities, cache.stats.stores), (3, 0));
    t.patch(&set(4, 3, block(&[px(1, 160.), px(2, 64.), vec![40, 1]])))
        .unwrap();
    let hit = frame(&mut t);
    assert!(hit.same_drawing(&last));
    assert_eq!(hit.hits.target_at(hit.viewport, 50., 10.).unwrap().1, 4);
    assert_eq!(
        t.output.probe.counts(),
        [changed, changed, Counts::default()]
    );
    let k = t.elements.ids[&4];
    t.layers
        .invalidate_composition(k, t.elements.depth(k), paint::Outputs::Draw);
    let equal = frame(&mut t);
    assert!(equal.same_drawing(&last));
    // Even an extra replay of that unchanged target is not an opportunity.
    cache.raster(&equal).unwrap();
    assert_eq!(cache.stats.opportunities, 3);
    assert_eq!(
        t.output.probe.counts(),
        [
            changed,
            changed,
            Counts {
                updates: 0,
                stops: 1
            }
        ]
    );
    t.patch(&set(5, 5, text("Other title"))).unwrap();
    let title = frame(&mut t);
    assert!(!title.same_drawing(&last));
    cache.raster(&title).unwrap();
    assert_eq!(cache.stats.opportunities, 3);
    assert_eq!(
        t.output.probe.counts()[2],
        Counts {
            updates: 1,
            stops: 1
        }
    );
}

#[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
#[test]
fn gpu_prefix_without_verified_disjoint_ink_stays_direct() {
    let mut t = fixture();
    let mut cache = LayerCache::default();
    let mut target = skia_safe::surfaces::raster_n32_premul((240, 80)).unwrap();
    for value in ["01", "02", "03"] {
        t.patch(&set(3, 5, text(value))).unwrap();
        let scene = frame(&mut t);
        assert!(scene.layer.is_some());
        GeometryPainter::default()
            .record_probe(target.canvas(), &scene, &mut cache)
            .unwrap();
    }
    assert_eq!((cache.stats.direct, cache.stats.opportunities), (3, 0));
}

#[test]
fn cold_store_hit_nested_change_and_pinned_old_frame_match_direct() {
    let mut t = fixture();
    let mut cache = LayerCache::default();
    let first = frame(&mut t);
    let check =
        |c: &mut LayerCache, s: &Scene| assert!(c.raster(s).unwrap() == s.rasterize().unwrap());
    check(&mut cache, &first);
    for value in ["01", "02", "03"] {
        t.patch(&set(3, 5, text(value))).unwrap();
        check(&mut cache, &frame(&mut t));
    }
    assert_eq!(
        (cache.stats.direct, cache.stats.stores, cache.stats.hits),
        (1, 1, 2)
    );
    t.patch(&set(5, 5, text("Other title"))).unwrap();
    check(&mut cache, &frame(&mut t));
    check(&mut cache, &first);
    assert_eq!(
        (cache.stats.direct, cache.stats.stores, cache.stats.hits),
        (3, 1, 2)
    );
}

use super::*;
use crate::raster_assets::Loader;
use crate::tree::tests::images::{GRID, WIDE, load, loader, path};
const INVERSE: &str = "test_assets/alpha_inverse.png";
fn art(name: &str, width: Option<f64>) -> Bytes {
    block(&[
        path(name),
        width.map_or(vec![1, 0], |w| px(1, w)),
        vec![2, 1],
        vec![40, 1],
    ])
}
fn document(image: Bytes, height: Option<f64>, animated: bool) -> Bytes {
    upload(&[
        node(1, 3, block(&[vec![1, 0]]), &[2, 3]),
        node(2, 3, attrs(height, animated, 5.), &[4, 6]),
        node(4, 9, image, &[]),
        node(6, 7, block(&[vec![1, 0]]), &[7]),
        node(7, 5, text("Caption"), &[]),
        node(
            3,
            4,
            block(&[vec![1, 0], px(2, 10.), color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ])
}
// With no bound source yet, ordinary Image supplies its usual placeholder
// extent, not the aspect ratio of either the previous or the requested file.
struct View {
    width: Option<f64>,
    scale: f32,
    viewport: f32,
}
impl View {
    fn plain(&self, bound: Option<&str>, height: Option<f64>, l: &mut Loader) -> Tree {
        let mut t = Tree::default();
        t.upload_scaled(
            &document(art(bound.unwrap_or(WIDE), self.width), height, false),
            self.scale,
        )
        .unwrap();
        if bound.is_some() {
            load(&mut t, l);
        }
        self.layout(&mut t);
        t
    }
    fn layout(&self, t: &mut Tree) {
        t.refresh(self.viewport * self.scale, 240. * self.scale, self.scale)
            .unwrap();
    }
    fn goal(&self, name: Option<&str>, l: &mut Loader) -> f64 {
        let t = self.plain(name, None, l);
        f64::from(t.layers.frames[t.elements.ids[&2]].height) / f64::from(self.scale)
    }
    fn check(
        &self,
        t: &mut Tree,
        at: Instant,
        name: Option<&str>,
        height: f64,
        l: &mut Loader,
    ) -> paint::Scene {
        let mut reference = self.plain(name, Some(height), l);
        t.sample_motion(at);
        self.layout(t);
        for (id, r) in reference.frames() {
            assert_eq!(t.layers.frames[t.elements.ids[&id]], r, "frame {id}");
        }
        let scene = t.seal().unwrap();
        let expected = reference.seal().unwrap();
        assert!(
            expected.rasterize().unwrap() == scene.rasterize().unwrap(),
            "ordinary RGBA at {height}"
        );
        for y in 0..(200. * self.scale) as usize {
            let hit = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, 5., y as f32 + 0.5)
                    .map(|(_, id, x, y)| (id, x, y))
            };
            assert_eq!(hit(&scene), hit(&expected));
        }
        scene
    }
}
#[test]
fn a_completed_aspect_change_retargets_from_installed_height_and_equal_dimensions_only_repaint() {
    for width in [None, Some(80.)] {
        let v = View {
            width,
            scale: 1.5,
            viewport: 106.,
        };
        let mut l = loader();
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let edit = |name| set(4, 9, art(name, width));
        p.apply(&document(art(WIDE, width), None, true), v.scale)
            .unwrap()
            .install_at(&mut t, start);
        load(&mut t, &mut l);
        let a = v.goal(Some(WIDE), &mut l);
        let b = v.goal(Some(GRID), &mut l);
        let mid = (a + b) / 2.;
        assert_eq!(b - a, if width.is_some() { 8. } else { 10. });
        let first = v.check(&mut t, start, Some(WIDE), a, &mut l);
        first.size_frame.observe(start);
        p.apply(&edit(GRID), v.scale)
            .unwrap()
            .install_at(&mut t, at(100));
        let (stale, request) = t.next_image().unwrap();
        p.apply(&edit(INVERSE), v.scale)
            .unwrap()
            .install_at(&mut t, at(200));
        assert!(!l.fulfill(request, |s| t.complete_image(&stale, s)));
        v.check(&mut t, at(300), Some(WIDE), a, &mut l)
            .size_frame
            .observe(at(300));
        assert!(!t.motion_active());
        let initial_reads = t.layers.content_operand_edges;
        load(&mut t, &mut l);
        v.check(&mut t, at(400), Some(INVERSE), a, &mut l)
            .size_frame
            .observe(at(400));
        assert_eq!(
            t.layers.content_operand_edges - initial_reads,
            2,
            "one endpoint read per ordinary child"
        );
        let pin = v.check(&mut t, at(900), Some(INVERSE), mid, &mut l);
        pin.size_frame.observe(at(900));
        let pixels = pin.rasterize().unwrap();
        p.apply(&edit(GRID), v.scale)
            .unwrap()
            .install_at(&mut t, at(900));
        let reads = t.layers.content_operand_edges;
        load(&mut t, &mut l);
        let other = v.check(&mut t, at(900), Some(GRID), mid, &mut l);
        assert!(pixels != other.rasterize().unwrap());
        other.size_frame.observe(at(900));
        drop(v.check(&mut t, at(1150), Some(GRID), a + (b - a) * 0.75, &mut l));
        assert_eq!(
            t.layers.content_operand_edges, reads,
            "same-size pixels or pulses refit the Column"
        );
        p.apply(&edit(WIDE), v.scale)
            .unwrap()
            .install_at(&mut t, at(1200));
        load(&mut t, &mut l);
        drop(v.check(&mut t, at(1200), Some(WIDE), mid, &mut l));
        v.check(&mut t, at(1600), Some(WIDE), mid, &mut l)
            .size_frame
            .observe(at(1600));
        v.check(&mut t, at(2100), Some(WIDE), (a + mid) / 2., &mut l)
            .size_frame
            .observe(at(2100));
        v.check(&mut t, at(2600), Some(WIDE), a, &mut l)
            .size_frame
            .observe(at(2600));
        assert!(!t.motion_active());
        assert!(pixels == pin.rasterize().unwrap());
    }
}
#[test]
fn pending_art_and_a_new_width_use_ordinary_image_reflow() {
    let mut v = View {
        width: None,
        scale: 1.,
        viewport: 106.,
    };
    let mut l = loader();
    let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&document(art(WIDE, None), None, true), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let pending = v.goal(None, &mut l);
    let wide = v.goal(Some(WIDE), &mut l);
    assert_eq!(pending - wide, 14.);
    v.check(&mut t, start, None, pending, &mut l)
        .size_frame
        .observe(start);
    load(&mut t, &mut l);
    v.check(&mut t, at(100), Some(WIDE), pending, &mut l)
        .size_frame
        .observe(at(100));
    let mid = (pending + wide) / 2.;
    v.check(&mut t, at(600), Some(WIDE), mid, &mut l)
        .size_frame
        .observe(at(600));
    v.viewport = 146.;
    let large = v.goal(Some(WIDE), &mut l);
    assert_eq!(large - wide, 20.);
    v.check(&mut t, at(700), Some(WIDE), mid, &mut l)
        .size_frame
        .observe(at(700));
    v.check(&mut t, at(1700), Some(WIDE), large, &mut l)
        .size_frame
        .observe(at(1700));
    assert!(!t.motion_active());
}

#[test]
fn refused_image_edits_preserve_bound_art_and_the_installed_transition() {
    let v = View {
        width: None,
        scale: 1.,
        viewport: 106.,
    };
    let full = document(art(WIDE, None), None, true);
    let measured = storage::Storage::default();
    let cap = {
        let mut p = Publisher::with_storage(0, measured.clone());
        let _cold = p.apply(&full, 1.).unwrap();
        measured.workspace.bytes().0
    };
    let mut p =
        Publisher::with_storage(0, storage::Storage::with_limits(8 << 20, 2 * cap, 8 << 20));
    let mut t = Tree::for_session(0);
    let mut l = loader();
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&full, 1.).unwrap().install_at(&mut t, start);
    let a = v.goal(None, &mut l);
    v.check(&mut t, start, None, a, &mut l)
        .size_frame
        .observe(start);
    load(&mut t, &mut l);
    let b = v.goal(Some(WIDE), &mut l);
    v.check(&mut t, at(100), Some(WIDE), a, &mut l)
        .size_frame
        .observe(at(100));
    let pin = v.check(&mut t, at(600), Some(WIDE), (a + b) / 2., &mut l);
    pin.size_frame.observe(at(600));
    let pixels = pin.rasterize().unwrap();
    let invalid = set(4, 9, block(&[path(GRID), vec![1, 0], vec![2, 0]]));
    assert!(
        p.apply(&invalid, 1.)
            .err()
            .unwrap()
            .contains("content height Column")
    );
    let ids: Vec<_> = (10..1010).collect();
    let children = [&[4, 6][..], &ids].concat();
    let records = std::iter::once(edges(2, 3, &children))
        .chain(ids.iter().map(|&id| node(id, 9, art(GRID, None), &[])))
        .collect::<Vec<_>>();
    let large = patch(2, 2, &records);
    assert_eq!(p.apply(&large, 1.).err().as_deref(), Some(storage::LIMIT));
    assert!(t.encode() == full);
    assert!(!t.needs_images());
    v.check(&mut t, at(850), Some(WIDE), a + (b - a) * 0.75, &mut l)
        .size_frame
        .observe(at(850));
    assert!(pixels == pin.rasterize().unwrap());
}

use super::*;

fn measure(s: &str) -> Rect {
    let mut r = Raster::default();
    r.tree.upload(&upload(&[node(1, 5, text(s), &[])])).unwrap();
    draw(&mut r);
    bounds(&r, 1)
}

fn visits(r: &Raster, pass: layers::Pass) -> Vec<u64> {
    r.tree
        .layers
        .trace
        .iter()
        .filter_map(|&(p, id, _)| (p == pass).then_some(id))
        .collect()
}

#[test]
fn a_label_resize_reaches_content_boxes_but_stops_at_the_first_fixed_box() {
    let label = |s| block(&[text(s)[2..].to_vec(), vec![40, 1]]);
    let fixed = block(&[px(1, 100.), px(2, 100.), vec![5, 2], vec![6, 2]]);
    let short = measure("Hi");
    let long = measure("Hello!");
    assert!(short.width < long.width);
    for (parents, edge) in [
        (vec![node(1, 1, block(&[]), &[3])], None),
        (vec![node(1, 4, block(&[]), &[3])], None),
        (vec![node(1, 4, fixed.clone(), &[3])], Some(100.)),
        (
            vec![
                node(1, 4, el_child::demand(160., 160.), &[2]),
                node(2, 4, fixed.clone(), &[3]),
            ],
            Some(160.),
        ),
    ] {
        let mut r = Raster::default();
        let parent = parents.len() as u64;
        let nodes = [parents, vec![node(3, 5, label("Hi"), &[])]].concat();
        r.tree.upload(&upload(&nodes)).unwrap();
        let first = draw(&mut r).to_vec();
        for (s, size) in [("Hello!", long), ("Hi", short)] {
            let before = r.tree.layers.intrinsic.fixed;
            r.tree.patch(&set(3, 5, label(s))).unwrap();
            draw(&mut r);
            // Measure visits the immediate parent in both cases. A fixed box
            // returns its literal demand without reading the child's fit.
            assert_eq!(visits(&r, Measure), [3, parent]);
            assert_eq!(
                r.tree.layers.intrinsic.fixed - before,
                usize::from(edge.is_some())
            );
            assert_eq!(visits(&r, Place), [parent, 3]);
            if let Some(n) = edge {
                assert_eq!(
                    bounds(&r, parent),
                    Rect {
                        x: n - 100.,
                        y: n - 100.,
                        width: 100.,
                        height: 100.
                    }
                );
                assert_eq!(visits(&r, Flow), [3]);
                assert_eq!(visits(&r, Reflow), [3]);
            } else {
                assert_eq!(bounds(&r, parent), size);
                assert_eq!(visits(&r, Flow), [parent, 3]);
                assert_eq!(visits(&r, Reflow), [3, parent]);
            }
            assert_eq!(r.pixels() == first, s == "Hi");
            check_fresh(&r);
            let x = edge.map_or(0., |n| n - size.width);
            let y = edge.map_or(0., |n| n - size.height);
            assert_eq!(bounds(&r, 3), Rect { x, y, ..size });
            assert_eq!(r.hit_at(x + 0.5, y + 0.5), Some((3, 0.5, 0.5)));
            assert_eq!(r.hit_at(x - 0.5, y + 0.5), None);
            assert_eq!(r.hit_at(x + size.width + 0.5, y + 0.5), None);
            draw(&mut r);
            assert!(r.tree.layers.trace.is_empty());
        }
    }
}

use super::*;

pub(super) fn attrs(min: f64, max: f64, v: f64, step: f64) -> Bytes {
    block(&[
        number(80, min),
        number(81, max),
        number(82, v),
        number(83, step),
        vec![1, 0],
        px(2, 40.),
    ])
}
pub(super) fn tree(v: f64) -> Bytes {
    upload(&[
        node(1, 13, attrs(0., 100., v, 1.), &[2, 3, 4]),
        node(2, 4, block(&[px(2, 8.), color([40, 40, 40])]), &[]),
        node(3, 4, block(&[px(2, 8.), color([0, 255, 0])]), &[]),
        node(
            4,
            4,
            block(&[px(1, 20.), px(2, 20.), color([255, 0, 0]), vec![40, 1]]),
            &[],
        ),
    ])
}
#[test]
fn rail_width_is_an_offer_not_an_intrinsic_and_real_viewport_changes_recompute_it() {
    let mut r = Raster::default();
    r.tree.upload(&tree(25.)).unwrap();
    r.draw(200., 40., 1.).unwrap();
    assert_eq!(bounds(&r, 3).width, 45.);
    r.tree.patch(&set(1, 13, attrs(0., 100., 75., 1.))).unwrap();
    r.draw(200., 40., 1.).unwrap();
    assert_eq!((bounds(&r, 3).width, bounds(&r, 4).x), (135., 135.));
    assert!(!(1..=4).any(|k| ran(&r, Measure, k)));
    for (w, scale, travel) in [
        (12., 1., 0.),
        (200., 1., 180.),
        (200., 2., 160.),
        (60., 1., 40.),
    ] {
        r.draw(w, 80., scale).unwrap();
        let t = bounds(&r, 2);
        assert_eq!((t.x, t.width), (10. * scale, travel));
        assert_eq!(bounds(&r, 4).x, travel * 0.75);
        assert_eq!(bounds(&r, 3).width, travel * 0.75);
    }
    // Moving a former rail outside the slider restores its automatic width.
    r.tree
        .patch(&patch(1, 5, &[node(5, 1, block(&[]), &[3])]))
        .unwrap();
    draw(&mut r);
    assert_eq!(bounds(&r, 3).width, 0.);
}
#[test]
fn invalid_slider_parameters_and_slot_edits_refuse_atomically_in_both_ingresses() {
    let mut writer = Publisher::new(0);
    let mut actor = Tree::for_session(0);
    let mut t = Tree::default();
    let wire = tree(25.);
    t.upload(&wire).unwrap();
    writer.apply(&wire, 1.).unwrap().install(&mut actor);
    let old = t.encode();
    actor.refresh(200., 40., 1.).unwrap();
    let pinned = actor.seal().unwrap();
    let before = pinned.rasterize().unwrap();
    let with_extra = |field: Bytes| {
        let mut a = attrs(0., 1., 0.5, 0.);
        a[1] += 1;
        a.extend(field);
        set(1, 13, a)
    };
    for bad in [
        set(1, 13, attrs(5., 5., 4., 0.)),
        set(1, 13, attrs(0., 1., f64::NAN, 0.)),
        set(1, 13, attrs(0., 1., 0., -1.)),
        set(1, 13, attrs(0., f64::INFINITY, 0., 0.)),
        with_extra(number(80, 0.)),
        with_extra(vec![88, 1]),
        with_extra(vec![56, 2]),
        set(1, 13, block(&[number(82, 5.)])),
        set(2, 4, block(&[vec![1, 1]])),
        order(1, 13, &[2, 4]),
        order(1, 13, &[4, 3, 2]),
        patch(3, 0, &[]),
        patch(2, 6, &[node(6, 4, block(&[px(1, 1.)]), &[])]),
    ] {
        let why = t.patch(&bad).unwrap_err();
        assert_eq!(writer.apply(&bad, 1.).err(), Some(why));
        assert_eq!(t.encode(), old);
    }
    // Values on the wire need not come from the normalizing Elixir helper.
    for (v, expected) in [(-100., 0.), (11.5, 45.), (16.9, 90.), (500., 180.)] {
        let edit = set(1, 13, attrs(10., 22., v, 3.));
        t.patch(&edit).unwrap();
        writer.apply(&edit, 1.).unwrap().install(&mut actor);
        for tree in [&mut t, &mut actor] {
            tree.refresh(200., 40., 1.).unwrap();
            assert_eq!(tree.layers.frames[tree.elements.ids[&3]].width, expected);
        }
    }
    assert_eq!(pinned.rasterize().unwrap(), before);
}

#[test]
fn turned_thumb_reserves_occupied_width_not_its_unturned_border_box() {
    let mut r = Raster::default();
    r.tree.upload(&tree(50.)).unwrap();
    for (angle, travel) in [(90., 192.), (0., 180.)] {
        let thumb = block(&[px(1, 20.), px(2, 8.), number(79, angle)]);
        r.tree.patch(&set(4, 4, thumb)).unwrap();
        r.draw(200., 40., 1.).unwrap();
        assert_eq!(bounds(&r, 2).width, travel);
        assert_eq!(bounds(&r, 2).x, (200. - travel) / 2.);
        assert_eq!(bounds(&r, 4).x, travel / 2.);
    }
}

#[test]
fn unfunded_slider_histories_refuse_the_whole_draft_before_changing_the_installed_grab() {
    use crate::tree::slider::{Edit, Inbox};
    let mut t = Tree::for_session(0);
    let mut w =
        Publisher::with_storage(0, storage::Storage::with_limits(1 << 20, 1 << 29, 1 << 20));
    w.apply(&tree(0.), 1.).unwrap().install(&mut t);
    t.refresh(200., 40., 1.).unwrap();
    let scene = t.seal().unwrap();
    let nav = scene.navigation.as_ref().unwrap();
    let k = nav.tab(None, false).unwrap().key;
    let (ep, _) = nav.slider(k).unwrap();
    let ids: Vec<_> = (0..32).map(|i| 10 + 4 * i).collect();
    let records = std::iter::once(node(500, 3, block(&[]), &ids))
        .chain(ids.iter().flat_map(|&id| {
            [
                node(id, 13, attrs(0., 100., 50., 5.), &[id + 1, id + 2, id + 3]),
                node(id + 1, 4, block(&[]), &[]),
                node(id + 2, 4, block(&[]), &[]),
                node(id + 3, 4, block(&[]), &[]),
            ]
        }))
        .collect::<Vec<_>>();
    assert_eq!(
        w.apply(&patch(1, 500, &records), 1.).err().as_deref(),
        Some(storage::LIMIT)
    );
    let inbox = Inbox::default();
    assert!(
        inbox
            .edit(
                k,
                ep,
                Edit::Point(0.5),
                Some(crate::tree::slider::DEFAULT_TTL),
                |v| assert_eq!(v, 50.)
            )
            .unwrap()
    );
    w.apply(&set(1, 13, attrs(0., 100., 50., 1.)), 1.)
        .unwrap()
        .install(&mut t);
    assert!(inbox.collect(&mut t));
    t.refresh(200., 40., 1.).unwrap();
    assert_eq!(t.layers.frames[t.elements.ids[&3]].width, 90.);
}

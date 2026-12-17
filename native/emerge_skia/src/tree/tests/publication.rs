use super::*;
mod proposals;
use std::sync::Arc;

#[test]
fn two_unconsumed_revisions_share_untouched_orders_and_layout_uses_the_final_one() {
    let mut writer = Publisher::new(80);
    let mut apply = |bytes: &[u8]| writer.apply(bytes, 1.);
    let mut actor = Tree::for_session(0);
    let attrs = |c| block(&[px(1, 20.), px(2, 20.), color(c), vec![40, 1]]);
    let leaf = |id, c| node(id, 4, attrs(c), &[]);
    let full = |c| {
        upload(&[
            node(1, 1, block(&[]), &[2, 3]),
            leaf(2, c),
            leaf(3, [0, 255, 0]),
        ])
    };
    apply(&full([255, 0, 0])).unwrap().install(&mut actor);
    actor.refresh(80., 20., 1.).unwrap();
    let a = actor.seal().unwrap();
    let k = actor.elements.ids[&1];
    let root = actor
        .elements
        .attrs
        .version
        .as_ref()
        .unwrap()
        .get(k)
        .unwrap()
        .clone();
    let b = apply(&set(2, 4, attrs([0, 0, 255]))).unwrap();
    assert!(apply(&patch(1, 1, &[edges(1, 1, &[2, 4])])).is_err());
    let c = apply(&set(2, 4, attrs([255, 0, 0]))).unwrap();
    assert_eq!(actor.encode(), full([255, 0, 0]));
    b.install(&mut actor);
    c.install(&mut actor);
    assert!(Arc::ptr_eq(
        &root,
        actor
            .elements
            .attrs
            .version
            .as_ref()
            .unwrap()
            .get(k)
            .unwrap()
    ));
    let passes = actor.layers.invalidation_passes;
    actor.refresh(80., 20., 1.).unwrap();
    assert_eq!(actor.layers.invalidation_passes, passes + 1);
    assert!(actor.layers.trace.is_empty());
    let again = actor.seal().unwrap();
    assert!(Arc::ptr_eq(&a.drawing, &again.drawing));
    let old = a.hits.target_at(a.viewport, 5., 5.).unwrap().0;
    let remove = apply(&patch(2, 0, &[])).unwrap();
    let insert = apply(&patch(1, 1, &[edges(1, 1, &[2, 3]), leaf(2, [0, 0, 255])])).unwrap();
    remove.install(&mut actor);
    insert.install(&mut actor);
    actor.refresh(80., 20., 1.).unwrap();
    let blue = actor.seal().unwrap();
    assert!(!blue.hits.has_target(old));
    assert!(a.hits.has_target(old));
    assert_ne!(a.rasterize().unwrap(), blue.rasterize().unwrap());
    assert_eq!(actor.encode(), full([0, 0, 255]));
}

#[test]
fn reused_slots_split_and_collapse_without_aliasing_an_older_version() {
    use slotmap::Key as _;
    let storage = storage::Storage::default();
    let mut writer = Publisher::with_storage(80, storage.clone());
    let mut actor = Tree::for_session(0);
    let ids: Vec<_> = (2..=65).collect();
    let leaf = |id, rgb| {
        node(
            id,
            4,
            block(&[px(1, 8.), px(2, 8.), color(rgb), vec![40, 1]]),
            &[],
        )
    };
    let red = [255, 0, 0];
    let blue = [0, 0, 255];
    let row = |ids: &[u64], rgb| {
        upload(
            &std::iter::once(node(1, 2, block(&[vec![1, 0]]), ids))
                .chain(
                    ids.iter()
                        .map(|&id| leaf(id, if id == 2 { red } else { rgb })),
                )
                .collect::<Vec<_>>(),
        )
    };
    let check = |t: &mut Tree, bytes: &[u8]| {
        let mut detached = Tree::default();
        detached.upload(bytes).unwrap();
        let v = t.elements.attrs.version.as_ref().unwrap();
        let mut keys = Vec::new();
        v.each(|k, r| {
            assert_eq!(t.elements.ids[&r.id], k);
            assert!(Arc::ptr_eq(v.public(k).unwrap(), r));
            keys.push(k.data().as_ffi());
        });
        assert_eq!(keys.len(), t.elements.ids.len());
        assert!(keys.windows(2).all(|w| w[0] < w[1]));
        for w in [128., 96., 128.] {
            detached.refresh(w, 64., 1.).unwrap();
            t.refresh(w, 64., 1.).unwrap();
            for (id, frame) in detached.frames() {
                assert_eq!(t.frame_by_id(id), frame);
            }
        }
        let frame = t.seal().unwrap();
        assert_eq!(
            frame.rasterize().unwrap(),
            detached.seal().unwrap().rasterize().unwrap()
        );
        t.refresh(128., 64., 1.).unwrap();
        assert!(t.layers.trace.is_empty());
        frame
    };
    let full = row(&ids, red);
    writer.apply(&full, 1.).unwrap().install(&mut actor);
    let first = check(&mut actor, &full);
    let slot = |k: Key| k.data().as_ffi() as u32;
    let slots: std::collections::HashSet<_> =
        actor.elements.ids.values().copied().map(slot).collect();
    let old = actor.elements.attrs.version.clone().unwrap();
    let target = first.hits.target_at(first.viewport, 12., 4.).unwrap().0;
    let keep = &ids[..1];
    let reduced = row(keep, red);
    let remove = order(1, 2, keep);
    writer.apply(&remove, 1.).unwrap().install(&mut actor);
    let small = actor.elements.attrs.version.clone().unwrap();
    check(&mut actor, &reduced);

    let insert = patch(
        1,
        1,
        &std::iter::once(edges(1, 2, &ids))
            .chain(ids[1..].iter().map(|&id| leaf(id, blue)))
            .collect::<Vec<_>>(),
    );
    let mut stream = Stream::bounded(insert.len(), &storage).unwrap();
    stream.push(0, &insert).unwrap();
    let mut cancelled = writer.prepare(stream.finish().unwrap(), 1.).unwrap();
    assert!(!cancelled.apply_slice());
    writer.release(cancelled, false);
    assert_eq!(actor.encode(), reduced);
    writer.apply(&insert, 1.).unwrap().install(&mut actor);
    let mixed = actor.elements.attrs.version.clone().unwrap();
    let second = check(&mut actor, &row(&ids, blue));
    assert!(!second.hits.has_target(target));
    assert_eq!(
        second.hits.target_at(second.viewport, 12., 4.).unwrap().1,
        3
    );
    assert!(first.hits.has_target(target));
    let mut reused = 0;
    old.each(|k, r| {
        if r.id > 2 {
            assert!(small.get(k).is_none() && mixed.get(k).is_none());
            let new = actor.elements.ids[&r.id];
            assert!(old.public(new).is_none());
            reused += usize::from(slots.contains(&slot(new)));
        }
    });
    assert!(reused > 0);
    writer.apply(&remove, 1.).unwrap().install(&mut actor);
    check(&mut actor, &reduced);
    let end = actor.elements.attrs.version.clone().unwrap();
    assert_eq!(end.extent, small.extent);
    drop((writer, actor, old, small, mixed, first, second));
    assert_eq!(storage.document.bytes().0, end.extent);
    drop(end);
    assert_eq!(storage.document.bytes().0, 0);
}

#[test]
fn a_small_wire_can_displace_many_pages_but_one_apply_slice_cannot() {
    let ids: Vec<_> = (2..4098).collect();
    let wire = upload(
        &std::iter::once(node(1, 1, block(&[]), &ids))
            .chain(ids.iter().map(|&id| node(id, 6, block(&[]), &[])))
            .collect::<Vec<_>>(),
    );
    let storage = storage::Storage::default();
    let mut writer = Publisher::with_storage(0, storage.clone());
    let mut t = Tree::for_session(0);
    writer.apply(&wire, 1.).unwrap().install(&mut t);
    let remove = patch(1, 0, &[]);
    assert_eq!(remove.len(), 29);
    let mut stream = Stream::bounded(remove.len(), &storage).unwrap();
    stream.push(0, &remove).unwrap();
    let mut d = writer.prepare(stream.finish().unwrap(), 1.).unwrap();
    assert!(!d.apply_slice());
    writer.release(d, false);
    assert_eq!(t.encode(), wire);
    writer
        .apply(&set(2, 6, block(&[])), 1.)
        .unwrap()
        .install(&mut t);
    assert_eq!(t.encode(), wire);
    writer.apply(&remove, 1.).unwrap().install(&mut t);
    assert!(t.root.is_none());
}
#[test]
fn published_footprint_counts_shared_paths_once_in_the_current_root() {
    let s = storage::Storage::default();
    let mut w = Publisher::with_storage(0, s.clone());
    let mut t = Tree::for_session(0);
    for wire in [
        upload(&[
            node(1, 1, block(&[]), &[2, 3]),
            node(2, 6, block(&[]), &[]),
            node(3, 6, block(&[]), &[]),
        ]),
        patch(2, 0, &[]),
        set(3, 6, block(&[px(1, 8.)])),
    ] {
        w.apply(&wire, 1.).unwrap().install(&mut t);
    }
    let pin = t.elements.attrs.version.clone().unwrap();
    drop(t);
    drop(w);
    assert!(pin.extent > 0);
    assert_eq!(s.document.bytes().0, pin.extent);
    drop(pin);
    assert_eq!(s.document.bytes().0, 0);
}
#[test]
fn temporary_media_overlap_releases_credit_only_after_the_old_publication_retires() {
    let attr = |v| {
        let bytes = vec![v; 1024];
        block(&[[
            &[53, 3][..],
            &crate::raster_assets::digest(&bytes),
            &1024u32.to_be_bytes(),
            &bytes,
        ]
        .concat()])
    };
    let extent = attr(1).len() + 256;
    let s = storage::Storage::with_limits(1 << 20, 1 << 20, 3 * extent - 1);
    let mut w = Publisher::with_storage(0, s.clone());
    let old = w.apply(&upload(&[node(1, 9, attr(1), &[])]), 1.).unwrap();
    w.apply(&set(1, 9, attr(2)), 1.).unwrap();
    let next = set(1, 9, attr(3));
    assert_eq!(w.apply(&next, 1.).err().as_deref(), Some(storage::BUSY));
    w.trim_if_pressured();
    assert!(!s.available());
    drop(old);
    assert!(s.available());
    w.apply(&next, 1.).unwrap();
    drop(w);
    assert_eq!(s.media.bytes(), (0, 2 * extent));
}
#[test]
fn workspace_credit_follows_the_last_sealed_reader_not_just_the_old_tree() {
    let turns = [
        upload(&[node(1, 5, text(&"a".repeat(120)), &[])]),
        set(1, 5, text(&"b".repeat(121))),
        set(1, 5, text(&"c".repeat(122))),
    ];
    let generous = storage::Storage::default();
    let mut baseline = Publisher::with_storage(0, generous.clone());
    let mut t = Tree::for_session(0);
    for wire in &turns {
        baseline.apply(wire, 1.).unwrap().install(&mut t);
    }
    let cap = generous.workspace.bytes().0;
    drop((baseline, t));
    let s = storage::Storage::with_limits(1 << 20, 2 * cap, 1 << 20);
    let mut w = Publisher::with_storage(0, s.clone());
    let mut t = Tree::for_session(0);
    w.apply(&turns[0], 1.).unwrap().install(&mut t);
    t.refresh(100., 20., 1.).unwrap();
    let pin = t.seal().unwrap();
    w.apply(&turns[1], 1.).unwrap().install(&mut t);
    assert_eq!(w.apply(&turns[2], 1.).err().as_deref(), Some(storage::BUSY));
    assert!(!s.available());
    drop(pin);
    assert!(s.available());
    w.apply(&turns[2], 1.).unwrap().install(&mut t);
    drop((t, w));
    assert_eq!(s.workspace.bytes().0, 0);
}
#[test]
fn pinned_drawings_defer_collection_not_layout_or_new_edits() {
    let mut w = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let attrs = |width: u8| {
        block(&[
            px(1, f64::from(width)),
            px(2, 4.),
            color([width, 0, 0]),
            vec![40, 1],
        ])
    };
    let mut pins: Vec<_> = (1..=5)
        .map(|i| {
            let edit = if i == 1 {
                upload(&[node(1, 4, attrs(i), &[])])
            } else {
                set(1, 4, attrs(i))
            };
            w.apply(&edit, 1.).unwrap().install(&mut t);
            t.layout(16., 4., 1.).unwrap();
            assert!(t.collect_if_available());
            t.seal().unwrap()
        })
        .collect();
    for i in 6..=9 {
        w.apply(&set(1, 4, attrs(i)), 1.).unwrap().install(&mut t);
        t.layout(16., 4., 1.).unwrap();
        assert!(!t.collect_if_available());
        assert_eq!(t.frame(t.root.unwrap()).width, f32::from(i));
    }
    assert!(pins[0].hits.target_at(pins[0].viewport, 5., 1.).is_none());
    pins.pop();
    assert!(t.collect_if_available());
    let winner = t.seal().unwrap();
    assert_eq!(&winner.rasterize().unwrap()[4 * 8..4 * 9], &[9, 0, 0, 255]);
    assert!(winner.hits.target_at(winner.viewport, 8., 1.).is_some());
}

#[test]
fn an_outstanding_fit_cannot_replace_pixels_after_a_live_resize_and_remount() {
    let mut w = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let mut loader = images::image_loader(true, 0);
    w.apply(&images::story(images::WIDE, 1.), 1.)
        .unwrap()
        .install(&mut t);
    images::load(&mut t, &mut loader);
    t.refresh(180., 170., 1.).unwrap();
    images::load(&mut t, &mut loader);
    t.refresh(180., 170., 1.).unwrap();
    let a = t.seal().unwrap();
    let original = a.rasterize().unwrap();
    w.apply(&set(1, 3, block(&[px(1, 160.)])), 1.)
        .unwrap()
        .install(&mut t);
    t.refresh(180., 170., 1.).unwrap();
    assert!(t.seal().is_none());
    let (stale, req) = t.next_image().unwrap();
    w.apply(&patch(2, 0, &[]), 1.).unwrap().install(&mut t);
    w.apply(
        &patch(
            1,
            1,
            &[
                edges(1, 3, &[2, 3]),
                node(2, 9, images::attrs(images::GRID, 1.), &[]),
            ],
        ),
        1.,
    )
    .unwrap()
    .install(&mut t);
    assert!(!loader.fulfill(req, |s| t.complete_image(&stale, s)));
    images::load(&mut t, &mut loader);
    t.refresh(180., 170., 1.).unwrap();
    images::load(&mut t, &mut loader);
    t.refresh(180., 170., 1.).unwrap();
    let c = t.seal().unwrap();
    assert_ne!(c.rasterize().unwrap(), original);
    assert_eq!(a.rasterize().unwrap(), original);
    let hit = |s: &Scene| s.hits.target_at(s.viewport, 2., 43.).unwrap();
    assert_eq!((hit(&a).1, hit(&c).1), (3, 2));
}

#[test]
fn a_file_backdrop_rebinds_on_its_host_without_reviving_a_superseded_ticket() {
    let mut writer = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let mut loader = images::image_loader(true, 0);
    let file = |name: &str, tile| {
        [
            vec![12, 2, 1],
            (name.len() as u16).to_be_bytes().to_vec(),
            name.as_bytes().to_vec(),
            vec![tile],
        ]
        .concat()
    };
    let attrs = |bg: Bytes| block(&[px(1, 60.), px(2, 50.), vec![40, 1], bg]);
    let bmp = || attrs(file("test_assets/media.bmp", 2));
    let gif = || attrs(file("test_assets/media.gif", 2));
    let mut publish = |t: &mut Tree, wire: Bytes| writer.apply(&wire, 1.).unwrap().install(t);
    let frame = |t: &mut Tree| {
        t.refresh(60., 50., 1.).unwrap();
        t.seal().unwrap()
    };
    publish(&mut t, upload(&[node(1, 4, bmp(), &[])]));
    images::load(&mut t, &mut loader);
    t.refresh(60., 50., 1.).unwrap();
    let (ticket, req) = t.next_image().unwrap();
    assert!(
        matches!(&req, crate::raster_assets::Request::Fit(_,target) if *target == (9,8).into())
    );
    assert!(loader.fulfill(req, |s| t.complete_image(&ticket, s)));
    let first = frame(&mut t);
    let bytes = first.rasterize().unwrap();
    let marker = 4 * (2 * 60 + 4);
    assert_eq!(&bytes[marker..marker + 4], &[0, 0, 0, 255]);
    // Accepted A -> solid -> A before layout. The fresh A has no pixels yet.
    publish(&mut t, set(1, 4, attrs(color([0, 255, 0]))));
    publish(&mut t, set(1, 4, bmp()));
    let pending = frame(&mut t);
    assert_ne!(pending.rasterize().unwrap(), bytes);
    assert_eq!(
        pending
            .hits
            .target_at(pending.viewport, 32., 10.)
            .unwrap()
            .1,
        1
    );
    let (stale, req) = t.next_image().unwrap();
    publish(&mut t, set(1, 4, gif()));
    assert!(!loader.fulfill(req, |s| t.complete_image(&stale, s)));
    images::load(&mut t, &mut loader);
    t.refresh(60., 50., 1.).unwrap();
    let (fit, req) = t.next_image().unwrap();
    publish(&mut t, set(1, 4, attrs(color([0, 255, 0]))));
    assert!(!loader.fulfill(req, |s| t.complete_image(&fit, s)));
    let green = frame(&mut t);
    assert_eq!(
        &green.rasterize().unwrap()[marker..marker + 4],
        &[0, 255, 0, 255]
    );
    assert!(t.next_image().is_none());
    // Dimensions of non-leaf art never schedule measurement or placement.
    publish(&mut t, set(1, 4, gif()));
    images::load(&mut t, &mut loader);
    t.refresh(60., 50., 1.).unwrap();
    assert!(t.layers.trace.iter().all(|&(p, _, _)| p == Compose));
    images::load(&mut t, &mut loader);
    let final_frame = frame(&mut t);
    assert_eq!(
        &final_frame.rasterize().unwrap()[marker..marker + 4],
        &[0; 4]
    );
    assert_eq!(first.rasterize().unwrap(), bytes);
}

#[test]
fn grow_a_workspace_while_old_glyphs_hits_and_drawing_are_pinned() {
    let mut writer = Publisher::new(0);
    let mut actor = Tree::for_session(0);
    let mut expected = Raster::default();
    for (i, s) in ["AA", "BB", "a much longer text run", "i"]
        .into_iter()
        .enumerate()
    {
        let wire = if i == 0 {
            upload(&[node(1, 5, text(s), &[])])
        } else {
            set(1, 5, text(s))
        };
        let p = writer.apply(&wire, 1.).unwrap();
        p.install(&mut actor);
        actor.refresh(180., 170., 1.).unwrap();
        expected.tree.patch(&wire).unwrap();
        assert_eq!(
            actor.seal().unwrap().rasterize().unwrap(),
            draw(&mut expected)
        );
        assert_eq!(actor.encode(), expected.tree.encode());
    }
}

fn replace_text_row(target: u64, root: u64) -> Bytes {
    let children = (root + 1..=root + 64).collect::<Vec<_>>();
    patch(
        target,
        root,
        &std::iter::once(node(
            root,
            1,
            block(&[px(1, 160.), px(2, 32.), vec![40, 1]]),
            &children,
        ))
        .chain(children.iter().map(|&id| node(id, 5, text("a"), &[])))
        .collect::<Vec<_>>(),
    )
}

#[test]
fn live_key_room_is_padded_once_and_covers_staged_and_sparse_keys() {
    let mut writer = Publisher::new(80);
    let mut actor = Tree::for_session(0);
    writer
        .apply(&replace_text_row(0, 1), 1.)
        .unwrap()
        .install(&mut actor);
    let owners = Budget(80).capacity(65);
    assert_eq!(actor.layers.owners, owners);
    assert_eq!(actor.elements.slots.capacity(), owners);
    assert_eq!(actor.layers.frames.capacity(), owners);
    actor.refresh(160., 32., 1.).unwrap();
    let first = actor.seal().unwrap();
    let target = first.hits.target_at(first.viewport, 2., 2.).unwrap().0;

    // All payload indices can be recycled, but the writer must assign new
    // keys before retiring the first generation. Only key extent grows.
    writer
        .apply(&replace_text_row(1, 201), 1.)
        .unwrap()
        .install(&mut actor);
    let extent = actor.elements.slots.capacity();
    assert!(extent >= 130);
    assert_eq!(actor.layers.owners, owners);
    assert_eq!(actor.layers.frames.capacity(), extent);
    let (id, tail) = (202..=265)
        .map(|id| (id, actor.elements.ids[&id]))
        .max_by_key(|(_, key)| slotmap::Key::data(key).as_ffi() as u32)
        .unwrap();
    assert!(slotmap::Key::data(&tail).as_ffi() as u32 > owners as u32);
    // Drop all but a high key. A subsequent glyph-only workspace growth
    // must not use the (now tiny) live count to size any secondary map.
    writer
        .apply(&order(201, 1, &[id]), 1.)
        .unwrap()
        .install(&mut actor);
    writer
        .apply(&set(id, 5, text(&"x".repeat(256))), 1.)
        .unwrap()
        .install(&mut actor);
    actor.refresh(160., 32., 1.).unwrap();
    assert_eq!(actor.elements.slots.len(), 2);
    assert_eq!(actor.elements.ids[&id], tail);
    assert_eq!(actor.layers.frames.capacity(), extent);
    assert!(actor.layers.frames.contains_key(tail));
    let last = actor.seal().unwrap();
    assert_eq!(last.hits.target_at(last.viewport, 2., 2.).unwrap().1, 201);
    assert!(!last.hits.has_target(target));
    assert!(first.hits.has_target(target));
}

#[test]
fn rejected_key_only_growth_does_not_reprice_surviving_keys() {
    let cold = replace_text_row(0, 1);
    let generous = storage::Storage::default();
    let cap = {
        let mut writer = Publisher::with_storage(80, generous.clone());
        let _publication = writer.apply(&cold, 1.).unwrap();
        generous.workspace.bytes().0
    };
    let s = storage::Storage::with_limits(1 << 20, 2 * cap, 1 << 20);
    let mut writer = Publisher::with_storage(80, s.clone());
    let mut actor = Tree::for_session(0);
    writer.apply(&cold, 1.).unwrap().install(&mut actor);
    actor.refresh(160., 32., 1.).unwrap();
    let old = actor.seal().unwrap();
    assert_eq!(
        writer.apply(&replace_text_row(1, 201), 1.).err().as_deref(),
        Some(storage::LIMIT)
    );
    assert_eq!(actor.encode(), cold);
    let grant = actor.workspace.clone().unwrap();
    writer
        .apply(&set(65, 5, text("b")), 1.)
        .unwrap()
        .install(&mut actor);
    assert!(Arc::ptr_eq(&grant, actor.workspace.as_ref().unwrap()));
    assert_eq!(s.workspace.bytes().0, cap);
    actor.refresh(160., 32., 1.).unwrap();
    assert_eq!(old.hits.target_at(old.viewport, 2., 2.).unwrap().1, 1);
}

#[test]
fn a_spilled_journal_with_a_mixed_child_order_can_be_abandoned_then_replayed() {
    let ids = (2..18).collect::<Vec<_>>();
    let full = upload(
        &std::iter::once(node(1, 3, block(&[]), &ids))
            .chain(ids.iter().map(|&id| node(id, 5, text("old"), &[])))
            .collect::<Vec<_>>(),
    );
    let mut reordered = ids.clone();
    reordered.swap(12, 14);
    let edit = patch(
        1,
        1,
        &std::iter::once(edges(1, 3, &reordered))
            .chain(
                ids.iter()
                    .map(|&id| attr_record(id, 5, text(&format!("a new, out-of-line label {id}")))),
            )
            .collect::<Vec<_>>(),
    );
    let storage = storage::Storage::default();
    let mut writer = Publisher::with_storage(80, storage.clone());
    let mut live = Tree::for_session(0);
    writer.apply(&full, 1.).unwrap().install(&mut live);
    let pin = live.elements.attrs.version.clone().unwrap();
    let first = live.elements.ids[&ids[0]];
    // Split IDs and attributes across chunks; no prefix can depend on the caller's buffer.
    let mut stream = Stream::bounded(edit.len(), &storage).unwrap();
    for (i, chunk) in edit.chunks(7).enumerate() {
        stream.push(i * 7, chunk).unwrap();
    }
    let mut draft = writer.prepare(stream.finish().unwrap(), 1.).unwrap();
    while !draft.apply_slice() {}
    writer.release(draft, false);
    assert_eq!(live.encode(), full);
    writer.apply(&edit, 1.).unwrap().install(&mut live);
    let mut oracle = Tree::default();
    oracle.upload(&full).unwrap();
    oracle.patch(&edit).unwrap();
    assert_eq!(live.encode(), oracle.encode());
    assert_eq!(pin.get(first).unwrap().block.raw.as_slice(), text("old"));
    assert_eq!(live.elements.text(first), "a new, out-of-line label 2");
}

#[test]
fn five_readers_keep_their_ink_as_a_scrolling_field_grows_and_its_value_is_replaced() {
    let mut w = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let full = upload(&[
        node(1, 3, block(&[px(1, 96.), px(2, 32.), vec![8, 1]]), &[2]),
        node(2, 10, text("a"), &[]),
    ]);
    w.apply(&full, 1.).unwrap().install(&mut t);
    let k = t.elements.ids[&2];
    let key = Attachment(k, t.elements.slots[k].attachment);
    let field = t.elements.editors[&k].input.clone();
    let inbox = editor::Inbox::default();
    let mut pins: Vec<_> = (0..5)
        .map(|i| {
            if i != 0 {
                assert!(
                    inbox
                        .append(
                            key,
                            &field,
                            "b",
                            std::time::Instant::now(),
                            false,
                            |_| unreachable!()
                        )
                        .unwrap()
                );
                assert!(inbox.collect(&mut t));
            }
            t.refresh(96., 32., 1.).unwrap();
            let scene = t.seal().unwrap();
            let pixels = scene.rasterize().unwrap();
            (scene, pixels)
        })
        .collect();
    assert!(pins.windows(2).all(|p| p[0].1 != p[1].1));
    assert_eq!(t.encode(), full);
    w.apply(&set(2, 10, text("Z")), 1.).unwrap().install(&mut t);
    assert!(
        inbox
            .append(
                key,
                &field,
                "late",
                std::time::Instant::now(),
                false,
                |_| unreachable!()
            )
            .unwrap()
    );
    assert!(!inbox.collect(&mut t));
    assert_eq!(t.elements.editors[&k].value, "Z");
    for (scene, pixels) in &pins {
        assert_eq!(scene.rasterize().unwrap(), *pixels);
    }
    pins.pop();
    t.refresh(96., 32., 1.).unwrap();
    assert!(t.seal().is_some());
}

#[test]
fn a_surviving_editor_moves_with_its_unacknowledged_text_but_a_remount_has_no_receipts() {
    let mut w = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let full = upload(&[node(1, 3, block(&[]), &[2]), node(2, 10, text("a"), &[])]);
    w.apply(&full, 1.).unwrap().install(&mut t);
    let old = t.elements.ids[&2];
    let key = Attachment(old, t.elements.slots[old].attachment);
    let field = t.elements.editors[&old].input.clone();
    let inbox = editor::Inbox::default();
    assert!(
        inbox
            .append(
                key,
                &field,
                "b",
                std::time::Instant::now(),
                true,
                |s| assert_eq!(s, "ab")
            )
            .unwrap()
    );
    // Reparent through a fresh El while the edit is still in the actor inbox.
    let moved = patch(1, 1, &[edges(1, 3, &[3]), node(3, 4, block(&[]), &[2])]);
    w.apply(&moved, 1.).unwrap().install(&mut t);
    assert!(inbox.collect(&mut t));
    assert_eq!(t.elements.editors[&old].value, "ab");
    w.apply(&patch(2, 0, &[]), 1.).unwrap().install(&mut t);
    let add = patch(3, 3, &[edges(3, 4, &[2]), node(2, 10, text("a"), &[])]);
    w.apply(&add, 1.).unwrap().install(&mut t);
    let remount = t.elements.ids[&2];
    assert_ne!(old, remount);
    assert!(
        inbox
            .append(
                key,
                &field,
                "c",
                std::time::Instant::now(),
                true,
                |s| assert_eq!(s, "abc")
            )
            .unwrap()
    );
    assert!(!inbox.collect(&mut t));
    assert_eq!(t.elements.editors[&remount].value, "a");
    w.apply(&set(2, 10, text("ab")), 1.)
        .unwrap()
        .install(&mut t);
    assert_eq!(t.elements.editors[&remount].value, "ab"); // not the old attachment's echo
}

#[cfg(all(
    target_os = "linux",
    any(
        feature = "vulkan",
        all(feature = "opengl", any(feature = "wayland", feature = "drm"))
    )
))]
#[test]
fn geometry_painter_replays_registered_outlines_from_the_sealed_frame() {
    let family = "same-name";
    let tag: Bytes = [18, 1]
        .into_iter()
        .chain((family.len() as u16).to_be_bytes())
        .chain(family.bytes())
        .collect();
    let scene = |bytes: &[u8], gap| {
        let doc = upload(&[
            node(
                1,
                4,
                block(&[
                    tag.clone(),
                    number(16, 24.),
                    number(49, gap),
                    number(50, gap),
                ]),
                &[2],
            ),
            node(2, 5, text("H H"), &[]),
        ]);
        let mut fonts = Catalog::new(true);
        fonts
            .register(
                family,
                400,
                false,
                bytes,
                &storage::Quota::detached_inline(),
            )
            .unwrap();
        let mut writer = Publisher::new(80);
        writer.set_fonts(fonts);
        let mut tree = Tree::for_session(0);
        writer.apply(&doc, 1.).unwrap().install(&mut tree);
        tree.refresh(120., 36., 1.).unwrap();
        tree.seal().unwrap()
    };
    let a = scene(
        include_bytes!("../../../../../priv/test_assets/Lobster-Regular.ttf"),
        0.,
    );
    let b = scene(text::BUNDLED_FONTS[4], 0.);
    let spaced = scene(text::BUNDLED_FONTS[4], 3.);
    let mut painter = GeometryPainter::default();
    let mut draw = |scene: &paint::Scene| {
        let mut surface = skia_safe::surfaces::raster_n32_premul((120, 36)).unwrap();
        painter.record(surface.canvas(), scene).unwrap();
        surface.peek_pixels().unwrap().bytes().unwrap().to_vec()
    };
    let first = draw(&a);
    assert!(first.iter().any(|&v| v != 0));
    let mono = draw(&b);
    assert_ne!(first, mono);
    let shifted = draw(&spaced);
    assert_ne!(shifted, mono);
    for (a, b) in mono
        .as_chunks::<{ 120 * 4 }>()
        .0
        .iter()
        .zip(shifted.as_chunks::<{ 120 * 4 }>().0)
    {
        assert_eq!(&a[..20 * 4], &b[..20 * 4]);
        assert_eq!(&a[20 * 4..111 * 4], &b[29 * 4..]);
    }
    assert_eq!(first, draw(&a));
}

#[test]
fn a_refused_custom_strike_keeps_the_accepted_text_and_old_pixels() {
    let lobster = include_bytes!("../../../../../priv/test_assets/Lobster-Regular.ttf");
    let quota =
        storage::Storage::with_limits(512 << 20, 1024 << 20, 2 * (lobster.len() * 2 + 150_000));
    let mut fonts = Catalog::default();
    fonts
        .register("local", 400, false, lobster, &quota.media)
        .unwrap();
    let mut writer = Publisher::with_storage(80, quota);
    writer.set_fonts(fonts);
    let family = block(&[b"\x12\x01\x00\x05local".to_vec()]);
    let first = upload(&[node(1, 3, family, &[2]), node(2, 5, text("Old"), &[])]);
    let mut tree = Tree::for_session(0);
    writer.apply(&first, 1.).unwrap().install(&mut tree);
    tree.refresh(120., 36., 1.).unwrap();
    let scene = tree.seal().unwrap();
    let old = scene.rasterize().unwrap();
    let children = (2..18).collect::<Vec<_>>();
    let edits = std::iter::once(edges(1, 3, &children))
        .chain(children.iter().skip(1).map(|&id| {
            node(
                id,
                5,
                block(&[number(16, id as f64), text("New")[2..].to_vec()]),
                &[],
            )
        }))
        .collect::<Vec<_>>();
    assert_eq!(
        writer.apply(&patch(1, 1, &edits), 1.).err().as_deref(),
        Some(storage::LIMIT)
    );
    assert_eq!(tree.encode(), first);
    assert_eq!(scene.rasterize().unwrap(), old);
    writer
        .apply(&set(2, 5, text("Fine")), 1.)
        .unwrap()
        .install(&mut tree);
    tree.refresh(120., 36., 1.).unwrap();
    assert_ne!(tree.seal().unwrap().rasterize().unwrap(), old);
}

#[test]
fn a_removal_retains_only_the_vacated_edges_of_surviving_hosts() {
    use nearby::mounted;
    // Host: [kept, removed wrapper, moved child]; two front panels. Keep
    // the wrapper's text under a new parent and promote the moved child.
    let leaf = |id| node(id, 4, block(&[]), &[]);
    let full = upload(&[
        mounted(node(1, 1, block(&[]), &[2, 3, 4]), &[(6, 7), (6, 8)]),
        leaf(2),
        node(3, 4, block(&[]), &[5]),
        node(5, 5, text("move me"), &[]),
        leaf(4),
        leaf(7),
        node(8, 4, block(&[]), &[9]),
        leaf(9),
    ]);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&full, 1.).unwrap().install(&mut t);
    let host = t.elements.ids[&1];
    let host = Attachment(host, t.elements.slots[host].attachment);
    let panels = mounted(edges(1, 1, &[4, 6, 2]), &[(6, 7)]);
    let next = patch(1, 1, &[panels, node(6, 4, block(&[]), &[5])]);
    let cut = p.apply(&next, 1.).unwrap();
    let sites = cut
        .departures(&t.elements)
        .map(|(k, site)| (t.elements.slots[k].id, site))
        .collect::<Vec<_>>();
    assert_eq!(
        sites,
        [
            (3, Some((host, None, 1))),
            (8, Some((host, Some(Slot::Front), 1)))
        ]
    );
    // Queue a sparse splice before the actor has applied the first cut.
    let second = p.apply(&patch(7, 10, &[leaf(10)]), 1.).unwrap();
    cut.install(&mut t);
    let moved = t.elements.ids[&5];
    assert_eq!(t.elements.slots[moved].parent, Some(t.elements.ids[&6]));
    assert_eq!(
        second.departures(&t.elements).collect::<Vec<_>>(),
        [(t.elements.ids[&7], Some((host, Some(Slot::Front), 0)))]
    );
    second.install(&mut t);
    let retire = p.apply(&patch(1, 4, &[]), 1.).unwrap();
    assert_eq!(
        retire.departures(&t.elements).collect::<Vec<_>>(),
        [(host.0, None)]
    );
    retire.install(&mut t);
    assert_eq!(t.root, Some(t.elements.ids[&4]));
}

#[test]
fn exhaustive_glyph_banks_keep_their_grant_and_pixels_until_the_last_reader() {
    let label = |c: char, n| text(&c.to_string().repeat(n));
    let full = upload(&[
        node(
            1,
            3,
            block(&[px(1, 160.), px(2, 40.), vec![7, 1], vec![40, 1]]),
            &[2],
        ),
        node(2, 5, label('A', 4096), &[]),
    ]);
    let next = set(2, 5, label('B', 4097));
    let last = set(2, 5, label('C', 4098));
    let install = |s| {
        let mut w = Publisher::with_storage(0, s);
        let mut t = Tree::for_session(0);
        w.apply(&full, 1.).unwrap().install(&mut t);
        (w, t)
    };
    let generous = storage::Storage::default();
    let (mut w, mut t) = install(generous.clone());
    for edit in [&next, &last] {
        w.apply(edit, 1.).unwrap().install(&mut t);
    }
    let cap = generous.workspace.bytes().0;
    let tight = storage::Storage::with_limits(1 << 24, 2 * cap, 1 << 24);
    let (mut w, mut t) = install(tight.clone());
    t.refresh(160., 40., 1.).unwrap();
    let pin = t.seal().unwrap();
    // Detached recording uses compact pages. Its pixels and routes are the oracle.
    let mut oracle = Tree::default();
    oracle.upload(&full).unwrap();
    oracle.refresh(160., 40., 1.).unwrap();
    let expected = oracle.seal().unwrap().rasterize().unwrap();
    assert_eq!(pin.rasterize().unwrap(), expected);
    w.apply(&next, 1.).unwrap().install(&mut t);
    assert_eq!(w.apply(&last, 1.).err().as_deref(), Some(storage::BUSY));
    assert!(!tight.available());
    assert_eq!(pin.rasterize().unwrap(), expected);
    assert_eq!(pin.hits.listener_at(pin.viewport, 3., 3.).unwrap().id, 1);
    drop(pin);
    assert!(tight.available());
    w.apply(&last, 1.).unwrap().install(&mut t);
    assert_eq!(tight.workspace.bytes().0, cap);
    oracle.patch(&next).unwrap();
    oracle.patch(&last).unwrap();
    for t in [&mut t, &mut oracle] {
        t.refresh(200., 50., 1.25).unwrap();
    }
    assert_eq!(
        t.seal().unwrap().rasterize().unwrap(),
        oracle.seal().unwrap().rasterize().unwrap()
    );
}

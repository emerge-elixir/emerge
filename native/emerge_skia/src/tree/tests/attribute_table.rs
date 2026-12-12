mod gradients;
use super::*;
use std::sync::Arc;

pub(super) fn table(target: u64, root: u64, defs: &[(u8, Bytes)], nodes: &[Bytes]) -> Bytes {
    b"EMRG\x0b"
        .iter()
        .copied()
        .chain(target.to_be_bytes())
        .chain(root.to_be_bytes())
        .chain((nodes.len() as u32).to_be_bytes())
        .chain((defs.len() as u32).to_be_bytes())
        .chain(defs.iter().flat_map(|(kind, raw)| {
            std::iter::once(*kind)
                .chain((raw.len() as u32).to_be_bytes())
                .chain(raw.iter().copied())
        }))
        .chain(nodes.iter().flatten().copied())
        .collect()
}
pub(super) fn record(id: u64, index: u32, kind: u8, kids: &[u64]) -> Bytes {
    id.to_be_bytes()
        .into_iter()
        .chain([kind, 3])
        .chain(index.to_be_bytes())
        .chain((kids.len() as u16).to_be_bytes())
        .chain(kids.iter().flat_map(|k| k.to_be_bytes()))
        .chain([0, 0])
        .collect()
}
fn full() -> Bytes {
    table(
        0,
        1,
        &[
            (1, block(&[])),
            (4, block(&[px(1, 20.), px(2, 20.), vec![40, 1]])),
        ],
        &[
            record(1, 0, 1, &[2, 3]),
            record(2, 1, 4, &[]),
            record(3, 1, 4, &[]),
        ],
    )
}
fn framed(wire: &[u8], store: &storage::Storage) -> Result<wire::stream::Rows, String> {
    let mut stream = Stream::bounded(wire.len(), store)?;
    for (i, one) in wire.chunks(1).enumerate() {
        stream.push(i, one)?;
    }
    stream.finish()
}
#[test]
fn shared_blocks_have_independent_occurrences_and_one_resident_charge() {
    let wire = full();
    let mut detached = Tree::default();
    detached.upload(&wire).unwrap();
    assert_eq!(detached.encode(), wire);
    let e = &detached.elements;
    let (a, b) = (e.ids[&2], e.ids[&3]);
    assert_eq!(e.attrs.blocks.len(), 2);
    assert_eq!(e.attrs.local_key(a), e.attrs.local_key(b));
    assert_eq!(e.raw(a).as_ptr(), e.raw(b).as_ptr());
    detached.refresh(80., 20., 1.).unwrap();
    let replacement = table(2, 2, &[(4, block(&[px(1, 8.)]))], &[record(2, 0, 4, &[])]);
    detached.patch(&replacement).unwrap();
    assert_eq!(
        detached.elements.slots[a].change.prior.local(),
        detached.elements.attrs.local_key(b)
    );
    detached.refresh(80., 20., 1.).unwrap();
    assert_eq!(detached.layers.frames[a].width, 8.);
    assert_eq!(detached.layers.frames[b].width, 20.);

    let store = storage::Storage::default();
    let mut writer = Publisher::with_storage(0, store.clone());
    let mut actor = Tree::for_session(0);
    let mut d = writer.prepare(framed(&wire, &store).unwrap(), 1.).unwrap();
    while !d.apply_slice() {}
    d.check_extent().unwrap();
    d.publish().install(&mut actor);
    writer.release(d, true);
    let old = actor.elements.attrs.version.clone().unwrap();
    let (a, b) = (actor.elements.ids[&2], actor.elements.ids[&3]);
    assert!(Arc::ptr_eq(
        &old.get(a).unwrap().block,
        &old.get(b).unwrap().block
    ));
    assert!(!Arc::ptr_eq(old.get(a).unwrap(), old.get(b).unwrap()));
    // Abandon an applied draft; its predicted releases must not decrement
    // the accepted root's block owner counts.
    let mut d = writer
        .prepare(framed(&replacement, &store).unwrap(), 1.)
        .unwrap();
    while !d.apply_slice() {}
    writer.release(d, false);
    writer.apply(&replacement, 1.).unwrap().install(&mut actor);
    let current = actor.elements.attrs.version.clone().unwrap();
    assert!(Arc::ptr_eq(
        &old.get(a).unwrap().block,
        &current.get(b).unwrap().block
    ));
    assert!(!Arc::ptr_eq(
        &current.get(a).unwrap().block,
        &current.get(b).unwrap().block
    ));
    drop((writer, actor, old));
    assert_eq!(store.document.bytes().0, current.extent);
}
#[test]
fn invalid_definitions_and_references_never_install() {
    let store = storage::Storage::default();
    let mut w = Publisher::with_storage(0, store.clone());
    let mut t = Tree::default();
    for bad in [
        table(0, 1, &[(4, block(&[]))], &[record(1, 1, 4, &[])]),
        table(0, 1, &[(3, block(&[]))], &[record(1, 0, 4, &[])]),
        table(0, 1, &[(4, vec![0, 1])], &[record(1, 0, 4, &[])]),
        table(
            0,
            1,
            &[(1, block(&[])), (1, block(&[]))],
            &[record(1, 0, 1, &[2]), record(2, 0, 1, &[])],
        ),
        full()[..32].to_vec(),
    ] {
        assert!(t.upload(&bad).is_err());
        assert!(framed(&bad, &store).and_then(|r| w.prepare(r, 1.)).is_err());
    }
    assert!(t.root.is_none());
    t.upload(&full()).unwrap();
    w.apply(&full(), 1.).unwrap();
}
#[test]
fn compact_wire_does_not_bypass_logical_declaration_limit() {
    let ids: Vec<_> = (2..2052).collect();
    let defs = [(1, block(&[])), (5, text(&"x".repeat(32_768)))];
    let nodes: Vec<_> = std::iter::once(record(1, 0, 1, &ids))
        .chain(ids.iter().map(|&id| record(id, 1, 5, &[])))
        .collect();
    let wire = table(0, 1, &defs, &nodes);
    assert!(wire.len() < 100_000);
    assert_eq!(
        Tree::default().upload(&wire).unwrap_err(),
        "expanded attributes exceed storage limit"
    );
    assert_eq!(
        Publisher::new(0).apply(&wire, 1.).err().unwrap(),
        "expanded attributes exceed storage limit"
    );
}

#[test]
fn invalid_key_lists_are_atomic_on_both_ingresses_and_equal_sites_share_only_the_descriptor() {
    use crate::{keys::CanonicalKey as K, tree::key_bindings::Phase};
    let fields = |list: Bytes| block(&[px(1, 20.), px(2, 20.), list]);
    let valid = key_list(
        70,
        &[("one", "a", 0, 0), ("two", "a", 0, 0), ("one", "a", 0, 0)],
    );
    let full = table(
        0,
        1,
        &[(1, block(&[])), (4, fields(valid.clone()))],
        &[
            record(1, 0, 1, &[2, 3]),
            record(2, 1, 4, &[]),
            record(3, 1, 4, &[]),
        ],
    );
    let mut t = Tree::for_session(0);
    let storage = storage::Storage::default();
    let mut w = Publisher::with_storage(0, storage.clone());
    w.apply(&full, 1.).unwrap().install(&mut t);
    let mut d = Tree::default();
    d.upload(&full).unwrap();
    assert_eq!(d.encode(), full);
    t.refresh(40., 20., 1.).unwrap();
    let scene = t.seal().unwrap();
    let nav = scene.navigation.as_ref().unwrap();
    let keys = [2, 3].map(|id| {
        let k = t.elements.ids[&id];
        Attachment(k, t.elements.slots[k].attachment)
    });
    assert_ne!(keys[0], keys[1]);
    let [a, b] = keys.map(|k| nav.bindings(k));
    assert!(a.same(b));
    assert!(a.routes(K::A, Phase::Press, 0).eq(["one", "two"]));
    let before = t.encode();
    let mut utf = key_list(68, &[("r", "a", 0, 0)]);
    utf[9] = 255;
    let mut trailing = valid.clone();
    trailing.push(0);
    trailing[4] += 1;
    let mut wrong_count = valid.clone();
    wrong_count[6] += 1;
    for list in [
        utf,
        trailing,
        wrong_count,
        key_list(68, &[("r", "a", 0, 2)]),
        key_list(69, &[("u", "bogus", 0, 0)]),
        key_list(70, &[("p", "b", 16, 0)]),
    ] {
        let edit = set(2, 4, fields(list));
        assert!(w.apply(&edit, 1.).is_err());
        assert!(d.patch(&edit).is_err());
        assert_eq!(d.encode(), full);
        assert_eq!(t.encode(), before);
    }
    let next = set(2, 4, fields(key_list(70, &[("new", "a", 1, 1)])));
    w.apply(&next, 1.).unwrap().install(&mut t);
    d.patch(&next).unwrap();
    t.refresh(40., 20., 1.).unwrap();
    let new = t.seal().unwrap();
    let n = new.navigation.as_ref().unwrap();
    assert!(
        n.bindings(keys[0])
            .routes(K::A, Phase::Press, 17)
            .eq(["new"])
    );
    assert!(n.bindings(keys[1]).same(b));
    assert!(a.routes(K::A, Phase::Press, 0).eq(["one", "two"]));
    // With both scenes pinned, only the two independent key programs (not
    // their records, style blocks or directory paths) retain document credit.
    let credit = keys.map(|k| {
        t.elements
            .attrs
            .version
            .as_ref()
            .unwrap()
            .get(k.0)
            .unwrap()
            .block
            .bindings
            .as_ref()
            .unwrap()
            .grant
            .bytes()
    });
    drop(t);
    drop(w);
    assert_eq!(
        storage.document.bytes().0,
        credit.into_iter().sum::<usize>()
    );
    drop(new);
    assert_eq!(storage.document.bytes().0, credit[1]);
    drop(scene);
    assert_eq!(storage.document.bytes().0, 0);
}

#[test]
fn a_refused_key_table_never_replaces_the_installed_binding() {
    use crate::{keys::CanonicalKey as K, tree::key_bindings::Phase};
    let attrs = |route: &str| block(&[px(1, 20.), px(2, 20.), key_list(68, &[(route, "a", 0, 0)])]);
    let full = upload(&[node(1, 4, attrs("old"), &[])]);
    let huge = set(1, 4, attrs(&"r".repeat(60_000)));
    let mut control = Publisher::new(0);
    control.apply(&full, 1.).unwrap();
    control.apply(&huge, 1.).unwrap();
    // The ~60k wire and raw block fit 160 KiB separately and together,
    // but their independently pinned route program must fit the draft too.
    let mut w = Publisher::with_storage(
        0,
        storage::Storage::with_limits(320 * 1024, 1 << 28, 1 << 20),
    );
    let mut t = Tree::for_session(0);
    w.apply(&full, 1.).unwrap().install(&mut t);
    t.refresh(20., 20., 1.).unwrap();
    let old = t.seal().unwrap();
    let n = old.navigation.as_ref().unwrap();
    let key = n.tab(None, false).unwrap().key;
    assert_eq!(w.apply(&huge, 1.).err().as_deref(), Some(storage::LIMIT));
    assert_eq!(t.encode(), full);
    w.apply(&set(1, 4, attrs("fits")), 1.)
        .unwrap()
        .install(&mut t);
    t.refresh(20., 20., 1.).unwrap();
    let next = t.seal().unwrap();
    assert!(n.bindings(key).routes(K::A, Phase::Down, 0).eq(["old"]));
    assert!(
        next.navigation
            .as_ref()
            .unwrap()
            .bindings(key)
            .routes(K::A, Phase::Down, 0)
            .eq(["fits"])
    );
}

#[test]
fn shared_slider_blocks_do_not_share_edits_and_a_moved_control_keeps_its_endpoint() {
    use crate::tree::slider::{Edit, Inbox, RESIDENT};
    let full = table(
        0,
        1,
        &[
            (3, block(&[])),
            (13, slider::attrs(0., 100., 0., 1.)),
            (4, block(&[px(2, 8.)])),
            (4, block(&[px(1, 20.), px(2, 20.)])),
        ],
        &[
            record(1, 0, 3, &[2, 6]),
            record(2, 1, 13, &[3, 4, 5]),
            record(6, 1, 13, &[7, 8, 9]),
            record(3, 2, 4, &[]),
            record(4, 2, 4, &[]),
            record(5, 3, 4, &[]),
            record(7, 2, 4, &[]),
            record(8, 2, 4, &[]),
            record(9, 3, 4, &[]),
        ],
    );
    let storage = storage::Storage::default();
    let mut w = Publisher::with_storage(0, storage.clone());
    let mut t = Tree::for_session(0);
    w.apply(&full, 1.).unwrap().install(&mut t);
    t.refresh(120., 80., 1.).unwrap();
    let scene = t.seal().unwrap();
    let nav = scene.navigation.as_ref().unwrap();
    let a = nav.tab(None, false).unwrap().key;
    let b = nav.tab(Some(a), false).unwrap().key;
    assert!(std::ptr::eq(&t.elements.attrs[a.0], &t.elements.attrs[b.0]));
    let (ep, _) = nav.slider(a).unwrap();
    assert!(!Arc::ptr_eq(ep, nav.slider(b).unwrap().0));
    let inbox = Inbox::default();
    assert!(
        inbox
            .edit(a, ep, Edit::Point(0.75), None, |_| unreachable!())
            .unwrap()
    );
    let moved = patch(
        1,
        1,
        &[
            edges(1, 3, &[10, 6]),
            node(10, 4, block(&[px(1, 120.)]), &[2]),
        ],
    );
    w.apply(&moved, 1.).unwrap().install(&mut t);
    assert!(inbox.collect(&mut t));
    t.refresh(120., 80., 1.).unwrap();
    assert_eq!(t.layers.frames[t.elements.ids[&4]].width, 75.);
    assert_eq!(t.layers.frames[t.elements.ids[&8]].width, 0.);
    // Two accepted resets in one layout turn return to the original authored
    // bytes, NOT to the fraction painted by a listener-free native edit.
    for value in [20., 0.] {
        w.apply(&set(2, 13, slider::attrs(0., 100., value, 1.)), 1.)
            .unwrap()
            .install(&mut t);
    }
    t.refresh(120., 80., 1.).unwrap();
    assert_eq!(t.layers.frames[t.elements.ids[&4]].width, 0.);
    drop(t);
    drop(w);
    assert_eq!(storage.document.bytes().0, 2 * RESIDENT);
    drop(scene);
    assert_eq!(storage.document.bytes().0, 0);
}

#[test]
fn malformed_mouse_flags_never_replace_the_accepted_binding() {
    let mut w = Publisher::new(0);
    let mut d = Tree::default();
    let mut live = Tree::for_session(0);
    let full = upload(&[node(1, 4, block(&[vec![43, 1]]), &[])]);
    d.upload(&full).unwrap();
    w.apply(&full, 1.).unwrap().install(&mut live);
    let before = live.encode();
    for tag in 41..=45 {
        let wire = set(1, 4, block(&[vec![tag, 2]]));
        assert_eq!(d.patch(&wire).unwrap_err(), "invalid boolean 2");
        assert_eq!(w.apply(&wire, 1.).err().unwrap(), "invalid boolean 2");
        assert_eq!(d.encode(), full);
        assert_eq!(live.encode(), before);
    }
}

#[test]
fn dormant_state_blocks_are_validated_atomically_on_both_ingresses() {
    let mut d = Tree::default();
    let mut w = Publisher::new(0);
    let mut live = Tree::for_session(0);
    let full = upload(&[node(1, 4, block(&[state(46, &[number(35, 0.5)])]), &[])]);
    d.upload(&full).unwrap();
    w.apply(&full, 1.).unwrap().install(&mut live);
    for fields in [
        vec![state(60, &[px(1, 10.)])],
        vec![state(46, &[state(59, &[])])],
        vec![state(59, &[vec![47, 2]])],
        vec![state(46, &[vec![40, 1]])],
        vec![state(60, &[number(31, 1e100)])],
        vec![state(46, &[number(16, f64::INFINITY)])],
        vec![state(46, &[number(16, 4.), number(16, 8.)])],
        vec![state(59, &[]), state(59, &[])],
        vec![vec![60, 0, 0, 0, 3, 0, 0, 0]],
    ] {
        let wire = set(1, 4, block(&fields));
        assert_eq!(
            d.patch(&wire).unwrap_err(),
            w.apply(&wire, 1.).err().unwrap()
        );
        assert_eq!(d.encode(), full);
        assert_eq!(live.encode(), full);
    }
}

#[test]
fn invalid_virtual_key_descriptors_refuse_the_whole_patch_on_both_ingresses() {
    let mut detached = Tree::default();
    let mut writer = Publisher::new(0);
    let mut live = Tree::for_session(0);
    let soft = soft_text("x");
    let full = upload(&[node(1, 4, block(std::slice::from_ref(&soft)), &[])]);
    detached.upload(&full).unwrap();
    writer.apply(&full, 1.).unwrap().install(&mut live);
    let before = live.encode();
    let bad_byte = |i, value| {
        let mut b = soft.clone();
        b[i] = value;
        vec![b]
    };
    for fields in [
        bad_byte(5, 3),
        bad_byte(6, 3),
        bad_byte(14, 0),
        bad_byte(17, 255),
        bad_byte(16, 0),
        vec![soft.clone(), soft.clone()],
        vec![soft.clone(), vec![40, 1]],
        vec![soft.clone(), vec![61, 1]],
        vec![soft.clone(), vec![88, 1]],
    ] {
        let patch = set(1, 4, block(&fields));
        assert!(writer.apply(&patch, 1.).is_err());
        assert!(detached.patch(&patch).is_err());
        assert_eq!(live.encode(), before);
        assert_eq!(detached.encode(), full);
    }
}

#[test]
fn every_kind_byte_has_one_meaning_on_both_ingresses() {
    use Shape::*;
    for (tag, shape) in [
        (1, Row),
        (2, WrappedRow),
        (3, Column),
        (4, El),
        (5, Text),
        (6, Empty),
        (7, Paragraph),
        (8, TextColumn),
        (9, Image),
        (10, TextInput),
        (11, Video),
        (12, Multiline),
        (13, Slider),
        (14, WrappedColumn),
    ] {
        let wire = match shape {
            Slider => slider::tree(25.),
            Image => upload(&[node(1, tag, block(&[images::path(images::GRID)]), &[])]),
            Video => upload(&[node(1, tag, block(&[vec![62, 0, 1, b'v']]), &[])]),
            _ => upload(&[node(1, tag, block(&[]), &[])]),
        };
        let mut d = Tree::default();
        let mut live = Tree::for_session(0);
        d.upload(&wire).unwrap();
        Publisher::new(0)
            .apply(&wire, 1.)
            .unwrap()
            .install(&mut live);
        for tree in [&live, &d] {
            assert_eq!(tree.elements.slots[tree.root.unwrap()].shape, shape);
            assert_eq!(tree.encode(), wire);
        }
    }
    let mut p = Publisher::new(0);
    let mut d = Tree::default();
    let mut live = Tree::for_session(0);
    let old = upload(&[node(1, 14, block(&[]), &[])]);
    for tag in [0].into_iter().chain(15..=255) {
        let bad = upload(&[node(1, tag, block(&[]), &[])]);
        assert!(p.apply(&bad, 1.).is_err());
        assert!(d.upload(&bad).is_err());
    }
    p.apply(&old, 1.).unwrap().install(&mut live);
    d.upload(&old).unwrap();
    for tag in [0].into_iter().chain(15..=255) {
        let bad = set(1, tag, block(&[]));
        assert!(p.apply(&bad, 1.).is_err());
        assert!(d.patch(&bad).is_err());
        assert_eq!(d.encode(), old);
        assert_eq!(live.encode(), old);
    }
}

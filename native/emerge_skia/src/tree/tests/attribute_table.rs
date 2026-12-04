use super::*;
use std::sync::Arc;

fn table(target: u64, root: u64, defs: &[(u8, Bytes)], nodes: &[Bytes]) -> Bytes {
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
fn record(id: u64, index: u32, kind: u8, kids: &[u64]) -> Bytes {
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
        detached.elements.slots[a].change.attrs,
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

//! Change the second Text in two visible rows and the last off-screen row in
//! one live publication, then alternate edit/restore with the writer warmed.
//! The optional wires come from the public encoder.
use super::*;

fn wires() -> (Bytes, [Bytes; 2]) {
    if let Some(path) = std::env::var_os("ROWS_CONTENT_WIRE") {
        let edits = [".edit", ".restore"].map(|suffix| {
            let mut file = path.clone();
            file.push(suffix);
            std::fs::read(file).unwrap()
        });
        return (std::fs::read(path).unwrap(), edits);
    }
    let n = 256;
    let rows = (0..n).map(|i| 2 + 3 * i).collect::<Vec<_>>();
    let edits = [false, true].map(|restore| {
        let records = std::iter::once(edges(1, 3, &rows))
            .chain(
                [(0, "first"), (2, "third"), (rows.len() - 1, "final")]
                    .into_iter()
                    .flat_map(|(i, label)| {
                        let row = rows[i];
                        [
                            edges(row, 1, &[row + 1, row + 2]),
                            attr_record(row + 2, 5, text(if restore { "label" } else { label })),
                        ]
                    }),
            )
            .collect::<Vec<_>>();
        patch(1, 1, &records)
    });
    (scrolling::hit_storage::document(n, true, true, true), edits)
}

#[test]
fn fitting_row_content_edit_heap_gate() {
    heap_test(check);
}

fn check(c: Counter) {
    let (full, edits) = wires();
    let storage = storage::Storage::default();
    let mut writer = Publisher::with_storage(80, storage.clone());
    let mut t = Tree::for_session(0);
    writer
        .apply_at(&full, 1., Some(176.))
        .unwrap()
        .install(&mut t);
    let rows = t.elements.children(t.root.unwrap()).len();
    assert!(matches!(rows, 256 | 20_000));
    assert!(t.layers.parts.compact());
    let frame = |t: &mut Tree| {
        t.refresh(320., 176., 1.).unwrap();
        t.seal().unwrap()
    };
    let scroll_to = |t: &mut Tree, fraction, serial| {
        assert!(scrolling::set_input(t, 1, [0., fraction], serial, None));
        frame(t)
    };
    let front = frame(&mut t);
    let tail = scroll_to(&mut t, 1., 1);
    drop(scroll_to(&mut t, 0., 2));
    let before = front.rasterize().unwrap();
    let before_tail = tail.rasterize().unwrap();

    let mut apply = |t: &mut Tree, turn: usize, edit: &[u8]| {
        let (mut draft, prep) = c.measure(|| {
            let mut stream = Stream::bounded(edit.len(), &storage).unwrap();
            for (i, part) in edit.chunks(wire::stream::CHUNK).enumerate() {
                stream.push(i * wire::stream::CHUNK, part).unwrap();
            }
            writer
                .prepare_at(stream.finish().unwrap(), 1., Some(176.))
                .unwrap()
        });
        let requested = (c.requested)();
        c.zero("apply prepared multi-row content edit", || {
            while !draft.apply_slice() {}
        });
        draft.check_extent().unwrap();
        let (publication, commit) = c.measure(|| {
            let p = draft.publish();
            writer.release(draft, true);
            p
        });
        assert_eq!(
            publication.listener_handoff(t)[1],
            0,
            "edit must fit the installed workspace"
        );
        let install = c.count(|| publication.install(t));
        let (edited, update) = c.measure(|| frame(t));
        // First edit also needs directory pages; later turns recycle them.
        let (max_calls, max_requested) = if turn == 0 { (28, 8192) } else { (8, 5120) };
        assert!(
            prep[0] <= max_calls && prep[1] == 0 && requested <= max_requested,
            "turn {turn}: prepare {prep:?}, {requested} bytes (limits {max_calls} calls, {max_requested} bytes)"
        );
        assert_eq!(commit, [0; 3]);
        assert_eq!(install, [0; 3]);
        assert_eq!(update, [0; 3]);
        // Same collection notification as a live writer after the actor folds a publication.
        let reclaim = c.count(|| writer.collected());
        assert_eq!(reclaim[..2], [0; 2]);
        eprintln!(
            "{rows}-row content edit {turn} alloc/realloc/free: prepare {prep:?} ({requested} B), apply [0, 0, 0], commit {commit:?}, install {install:?}, refresh/seal {update:?}, reclaim {reclaim:?}"
        );
        edited
    };
    let edited = apply(&mut t, 0, &edits[0]);
    for (i, label) in [(0, "first"), (2, "third"), (rows - 1, "final")] {
        let row = t.elements.children(t.root.unwrap())[i];
        assert_eq!(t.elements.text(t.elements.children(row)[1]), label);
    }
    let target = |s: &paint::Scene, y| {
        let hit = s.hits.listener_at(s.viewport, 5., y).unwrap();
        (hit.key, hit.id, hit.local)
    };
    for (y, id) in [(5., 2), (69., 8)] {
        let (key, _, _) = target(&front, y);
        assert_eq!(target(&edited, y), (key, id, [5., 5.]));
    }
    let pixels = edited.rasterize().unwrap(); // pixel buffer deliberately outside the gate
    const STRIDE: usize = 320 * 4;
    for (row, (a, b)) in pixels
        .chunks(32 * STRIDE)
        .zip(before.chunks(32 * STRIDE))
        .enumerate()
    {
        assert_eq!(a != b, matches!(row, 0 | 2), "top window band {row}");
    }
    let last = c.zero("reveal edited tail with old readers", || {
        let last = scroll_to(&mut t, 1., 3);
        let (key, _, _) = target(&tail, 171.);
        assert_eq!(
            target(&last, 171.),
            (key, 2 + 3 * (rows as u64 - 1), [5., 27.])
        );
        last
    });
    let last = last.rasterize().unwrap();
    let start = (176 - 32) * STRIDE;
    assert!(last[..start] == before_tail[..start]);
    assert!(last[start..] != before_tail[start..]);
    let back = c.zero("return to edited front with old readers", || {
        scroll_to(&mut t, 0., 4)
    });
    assert!(back.rasterize().unwrap() == pixels);
    drop((back, edited));
    for turn in 1..5 {
        let next = apply(&mut t, turn, &edits[turn % 2]);
        let expected = if turn % 2 == 0 { &pixels } else { &before };
        assert!(next.rasterize().unwrap().as_slice() == expected);
    }
    // Same byte extent, an actual new glyph, both original readers pinned.
    let mut unicode = edits[0].clone();
    let at = unicode.windows(5).position(|w| w == b"first").unwrap();
    unicode[at..at + 5].copy_from_slice("λrst".as_bytes());
    text::take_queries();
    let next = apply(&mut t, 5, &unicode);
    assert_eq!(
        text::take_queries(),
        (0, 0),
        "window edits must not enter the cold scaler"
    );
    assert_ne!(next.rasterize().unwrap(), pixels);
    assert!(front.rasterize().unwrap() == before);
    assert!(tail.rasterize().unwrap() == before_tail);
}

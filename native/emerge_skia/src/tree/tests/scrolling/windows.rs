//! Five disjoint views of an outer port. A port in each row has a painted
//! anchor and an escaping panel. All five readers must keep the particular
//! group, material bytes, hit bindings and placements of *their* window.
use super::*;
use interaction::{
    Actions,
    styles::{Inbox, Selection},
};

fn gradient(a: [u8; 3], b: [u8; 3]) -> Bytes {
    let stops = [a, b].map(|[r, g, b]| [r, g, b, 255]);
    let paint = motion::materials::gradient(&stops, 90.);
    [&[12, 0][..], &paint[1..]].concat()
}

fn attrs(base: &[Bytes], states: &[(u8, Vec<Bytes>)], active: Option<bool>) -> Bytes {
    let fields = states.iter().flat_map(|(tag, fields)| match active {
        None => vec![state(*tag, fields)],
        Some(true) => fields.clone(), // independent, ordinary authored attributes
        Some(false) => Vec::new(),
    });
    block(&base.iter().cloned().chain(fields).collect::<Vec<_>>())
}

fn document(active: Option<u64>) -> Bytes {
    let ids = [10, 20, 30, 40, 50];
    let port = node(
        1,
        3,
        block(&[px(1, 64.), px(2, 32.), vec![7, 1], color([255; 3])]),
        &ids,
    );
    let rows = ids.into_iter().flat_map(|id| {
        let ink = (id * 3) as u8;
        let on = active.map(|selected| selected == id);
        let inner = attrs(
            &[px(1, 64.), px(2, 48.), vec![7, 1], vec![43, 1]],
            &[(46, vec![number(35, 0.7)])],
            on,
        );
        let shadow = [52, 1]
            .into_iter()
            .chain([3f64, 1., 2., 1.].into_iter().flat_map(f64::to_be_bytes))
            .chain([0, ink, 0, 0, 0])
            .collect();
        let anchor = attrs(
            &[
                px(1, 62.),
                px(2, 44.),
                vec![43, 1],
                vec![57, 1],
                color([30; 3]),
            ],
            &[
                (46, vec![gradient([ink, 90, 130], [80, 10, ink])]),
                (59, vec![shadow]),
            ],
            on,
        );
        let panel = attrs(
            &[
                px(1, 20.),
                px(2, 16.),
                vec![40, 1],
                vec![42, 1],
                vec![43, 1],
                vec![45, 1],
            ],
            &[
                (46, vec![gradient([0, ink, 30], [ink, 90, 120])]),
                (60, vec![number(35, 0.5)]),
            ],
            on,
        );
        [
            node(id, 3, inner, &[id + 1, id + 3]),
            mounted(node(id + 1, 4, anchor, &[]), &[(6, id + 2)]),
            node(id + 2, 4, panel, &[]),
            node(id + 3, 4, block(&[px(1, 64.), px(2, 40.)]), &[]),
        ]
    });
    upload(&std::iter::once(port).chain(rows).collect::<Vec<_>>())
}

fn frame(t: &mut Tree) -> Scene {
    t.refresh(64., 32., 1.).unwrap();
    t.seal().unwrap()
}

#[test]
fn disjoint_styled_windows_pin_their_own_escaped_targets_and_effective_materials() {
    use scrolling::recordings::move_to;
    let mut live = Tree::for_session(0);
    let mut publisher = Publisher::new(0);
    publisher
        .apply(&document(None), 1.)
        .unwrap()
        .install(&mut live);
    let inbox = Inbox::default();
    let pins = (0..5)
        .map(|i| {
            let id = 10 * (i + 1);
            let mut authored = Tree::with_headroom(0);
            authored.upload(&document(Some(id))).unwrap();
            if i != 0 {
                drop(frame(&mut authored));
                for t in [&mut authored, &mut live] {
                    move_to(t, 1, (48 * i) as f64, i);
                }
            }
            let before = frame(&mut live);
            let nav = before.navigation.as_ref().unwrap();
            let leaf = before
                .hits
                .match_at(before.viewport, 6., 7., Actions::HOVER)
                .unwrap();
            assert_eq!((leaf.id, leaf.local), (id + 2, [6., 7.]));
            let k = live.elements.ids[&(id + 1)];
            let on = Selection {
                over: nav.hover_chain(leaf.key).collect(),
                focus: Some(Attachment(k, live.elements.slots[k].attachment)),
                down: Some(leaf.key),
                ..Selection::default()
            };
            assert!(inbox.post(&on));
            assert!(inbox.collect(&mut live, false));
            let ordinary = before.rasterize().unwrap();
            drop(before);
            let active = frame(&mut live);
            let expected = frame(&mut authored).rasterize().unwrap();
            assert!(ordinary != expected, "inactive row {id}");
            assert!(active.rasterize().unwrap() == expected, "styled row {id}");
            (active, expected, leaf)
        })
        .collect::<Vec<_>>();

    for (f, expected, leaf) in &pins {
        assert!(f.rasterize().unwrap() == *expected);
        for mask in [Actions::HOVER, Actions::MOUSE_UP, !Actions::STYLE] {
            let h = f.hits.match_at(f.viewport, 6., 7., mask).unwrap();
            assert_eq!((h.key, h.local), (leaf.key, leaf.local));
        }
        let off = f.hits.captured(leaf.key, 74., -8.).unwrap();
        assert_eq!((off.id, off.local), (leaf.id, [74., -8.]));
        let (port, axis) = f.hits.region_at(f.viewport, 30., 8.).unwrap();
        assert_eq!((port.id, axis), (leaf.id - 2, None));
    }
}

use super::*;
use interaction::styles::{Inbox, Selection};

fn mixed(count: u32, angle: f64) -> Bytes {
    let stops = [0, 1, 2, 3, 1, 4, 5, 6, 128, 2, 0, 3, b'r', b'e', b'd'];
    [3].into_iter()
        .chain(count.to_be_bytes())
        .chain(stops)
        .chain(angle.to_be_bytes())
        .collect()
}
fn field(tag: u8, paint: &[u8]) -> Bytes {
    match tag {
        12 => [&[12, 0][..], paint].concat(),
        52 => [
            vec![52, 1],
            boundaries::shadow([1., 2., 3., 4.], paint, false),
        ]
        .concat(),
        _ => [&[tag][..], paint].concat(),
    }
}
fn styled(tag: u8, paint: Bytes) -> Bytes {
    if tag == 0 {
        paint
    } else {
        state(tag, &[paint])
    }
}

#[test]
fn a_sparse_style_recolors_every_stop_only_while_selected() {
    let attrs = |ink| block(&[px(1, 32.), px(2, 81.), vec![40, 1], ink]);
    let full = |ink| upload(&[node(1, 4, attrs(ink), &[])]);
    let explicit =
        motion::materials::gradient(&[[1, 2, 3, 255], [4, 5, 6, 128], [255, 0, 0, 255]], 270.);
    let mut plain = Raster::default();
    plain.tree.upload(&full(field(12, &explicit[1..]))).unwrap();
    let expected = draw(&mut plain);
    let pixels = expected.as_chunks::<4>().0;
    assert_eq!(pixels[40 * 180 + 16], [2, 3, 3, 128]);
    assert!(pixels[16][0] > 200 && pixels[80 * 180 + 16][0] < 10);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let seal = |t: &mut Tree| {
        t.refresh(180., 170., 1.).unwrap();
        t.seal().unwrap()
    };
    p.apply(&full(color([0, 255, 0])), 1.)
        .unwrap()
        .install(&mut t);
    let first = seal(&mut t);
    let key = first.hits.target_at(first.viewport, 16., 40.).unwrap().0;
    let inbox = Inbox::default();
    for tag in [0, 46, 59, 60] {
        let ink = styled(tag, field(12, &mixed(3, -450.)));
        p.apply(&set(1, 4, attrs(ink)), 1.).unwrap().install(&mut t);
        if tag == 0 {
            assert!(seal(&mut t).rasterize().unwrap() == expected);
            continue;
        }
        let idle = seal(&mut t).rasterize().unwrap();
        assert!(idle.iter().all(|&b| b == 0));
        let mut selected = Selection::default();
        match tag {
            46 => selected.over.push(key),
            59 => selected.focus = Some(key),
            _ => selected.down = Some(key),
        }
        for (selection, want) in [(selected, expected), (Selection::default(), &idle[..])] {
            assert!(inbox.post(&selection));
            assert!(inbox.collect(&mut t, false));
            assert!(seal(&mut t).rasterize().unwrap() == want);
        }
    }
}

#[test]
fn no_partial_gradient_can_enter_even_an_inactive_paint_slot() {
    let valid = mixed(3, -450.);
    let nested = [&[3, 0, 0, 0, 2][..], &valid, &valid, &[0; 8]].concat();
    for slot in [12, 15, 17, 52, 63] {
        let kind = if slot == 63 { 9 } else { 4 };
        let attrs = |f: Bytes| {
            if kind == 9 {
                block(&[images::path("sample_assets/tile_quad.svg"), vec![64, 1], f])
            } else {
                block(&[f])
            }
        };
        let full = upload(&[node(1, kind, attrs(color([0, 255, 0])), &[])]);
        let mut d = Tree::default();
        let mut p = Publisher::new(0);
        let mut live = Tree::for_session(0);
        d.upload(&full).unwrap();
        p.apply(&full, 1.).unwrap().install(&mut live);
        for tag in [0, 46, 59, 60] {
            let good = field(slot, &valid);
            let accepted = d.encode();
            let bad = [
                mixed(0, 0.),
                mixed(1, 0.),
                mixed(u32::MAX, 0.),
                mixed(3, f64::NAN),
                mixed(3, f64::INFINITY),
                mixed(3, f64::NEG_INFINITY),
                nested.clone(),
                vec![99],
                [valid.clone(), vec![0]].concat(),
            ];
            for broken in (0..good.len())
                .map(|n| good[..n].to_vec())
                .chain(bad.iter().map(|b| field(slot, b)))
            {
                // Recompute both outer lengths: the color reader must detect the cut.
                let wire = set(1, kind, attrs(styled(tag, broken)));
                let err = d.patch(&wire).unwrap_err();
                assert_eq!(p.apply(&wire, 1.).err(), Some(err), "{slot} {tag}");
                assert_eq!(d.encode(), accepted);
                assert_eq!(live.encode(), accepted);
            }
            for paint in [&valid, &mixed(3, f64::MAX)] {
                let raw = attrs(styled(tag, field(slot, paint)));
                let wire = set(1, kind, raw.clone());
                d.patch(&wire).unwrap();
                p.apply(&wire, 1.).unwrap().install(&mut live);
                assert_eq!(d.encode(), upload(&[node(1, kind, raw, &[])]));
                assert_eq!(live.encode(), d.encode());
            }
        }
    }
}

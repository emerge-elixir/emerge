use super::*;
mod deadline;
use std::sync::Arc;
const LOBSTER: &[u8] = include_bytes!("../../../../../priv/test_assets/Lobster-Regular.ttf");

fn document() -> Bytes {
    upload(&[
        node(
            1,
            4,
            block(&[b"\x12\x01\x00\x05local".to_vec(), number(16, 22.)]),
            &[2],
        ),
        node(
            2,
            12,
            block(&[px(1, 102.), px(2, 48.), text("iiii WWWW 123")[2..].to_vec()]),
            &[],
        ),
    ])
}
fn prepare(w: &mut Publisher, bytes: &[u8], quota: &storage::Quota) -> Result<Draft, String> {
    let mut fonts = w.fonts().clone();
    fonts.register("local", 400, false, bytes, quota)?;
    w.prepare_fonts(fonts, 1., Some(48.))
}
fn publish(w: &mut Publisher, mut d: Draft) -> Publication {
    while !d.apply_slice() {}
    d.check_extent().unwrap();
    let p = d.publish();
    w.release(d, true);
    p
}
fn frame(t: &mut Tree) -> Scene {
    t.refresh(160., 48., 1.).unwrap();
    t.seal().unwrap()
}
fn stops(scene: &Scene, key: Attachment) -> Vec<usize> {
    let n = scene.navigation.as_ref().unwrap();
    (0..102)
        .map(|x| match n.pick(key, [x as f64, 5.], false, false) {
            Some(editor::Pick::Caret(i, false)) => i,
            _ => panic!("missing installed editor"),
        })
        .collect()
}
#[test]
fn five_font_readers_keep_their_own_glyphs_wrap_and_editor_stops() {
    let storage = storage::Storage::default();
    let mut w = Publisher::with_storage(0, storage.clone());
    let mut t = Tree::for_session(0);
    let wire = document();
    w.apply(&wire, 1.).unwrap().install(&mut t);
    let k = t.elements.ids[&2];
    let key = Attachment(k, t.elements.slots[k].attachment);
    let field = t.elements.editors[&k].input.clone();
    let inbox = editor::Inbox::default();
    assert!(
        inbox
            .append(key, &field, "!", std::time::Instant::now(), true, |_| ())
            .unwrap()
    );
    assert!(inbox.collect(&mut t));
    let first = frame(&mut t);
    let initial = stops(&first, key);
    let pins = [
        LOBSTER,
        text::BUNDLED_FONTS[4],
        text::BUNDLED_FONTS[1],
        LOBSTER,
    ]
    .map(|bytes| {
        let d = prepare(&mut w, bytes, &storage.media).unwrap();
        let ready = publish(&mut w, d);
        assert_eq!(stops(&first, key), initial);
        ready.install(&mut t);
        let scene = frame(&mut t);
        assert!(Arc::ptr_eq(
            scene.navigation.as_ref().unwrap().editor(key).unwrap(),
            &field
        ));
        assert_eq!(t.elements.editors[&k].value, "iiii WWWW 123!");
        let pixels = scene.rasterize().unwrap();
        let picks = stops(&scene, key);
        (scene, pixels, picks)
    });
    assert_ne!(pins[0].1, pins[1].1);
    assert_ne!(pins[0].2, pins[1].2);
    assert_eq!(pins[0].1, pins[3].1);
    assert_eq!(pins[0].2, pins[3].2);
    assert_eq!(stops(&first, key), initial);
    for (scene, pixels, picks) in pins {
        assert_eq!(scene.rasterize().unwrap(), pixels);
        assert_eq!(stops(&scene, key), picks)
    }
    assert_eq!(t.encode(), wire);
}
#[test]
fn unadmitted_strike_replacement_does_not_change_the_accepted_catalog_or_picks() {
    let storage =
        storage::Storage::with_limits(512 << 20, 1024 << 20, 2 * (2 * LOBSTER.len() + 8192));
    let mut w = Publisher::with_storage(0, storage.clone());
    let mut t = Tree::for_session(0);
    w.apply(&document(), 1.).unwrap().install(&mut t);
    let old = frame(&mut t);
    let k = t.elements.ids[&2];
    let key = Attachment(k, t.elements.slots[k].attachment);
    let catalog = w.fonts().clone();
    assert_eq!(
        prepare(&mut w, LOBSTER, &storage.media).err().as_deref(),
        Some(storage::LIMIT)
    );
    assert!(w.fonts().same(&catalog));
    w.apply(&[], 1.).unwrap().install(&mut t);
    let again = frame(&mut t);
    assert_eq!(stops(&old, key), stops(&again, key));
    assert_eq!(old.rasterize().unwrap(), again.rasterize().unwrap());
}

#[test]
fn new_unicode_in_a_retained_strike_matches_fresh_layout_with_the_old_reader_pinned() {
    let mut writer = Publisher::new(80);
    let mut live = Tree::for_session(0);
    let paragraph = |value| {
        upload(&[
            node(1, 7, block(&[px(1, 54.), number(16, 17.5)]), &[2, 3]),
            node(2, 5, text("j A"), &[]),
            node(3, 5, text(value), &[]),
        ])
    };
    let picture = |t: &mut Tree, scale| {
        t.refresh(160., 120., scale).unwrap();
        t.seal().unwrap()
    };
    writer
        .apply(&paragraph("A"), 1.)
        .unwrap()
        .install(&mut live);
    let old = picture(&mut live, 1.);
    let old_pixels = old.rasterize().unwrap();
    // Same occurrence, face and size; only the bytes of its text change.
    let value = "\u{200b} λǺ Склад e\u{301} \u{10ffff}";
    let edit = set(3, 5, text(value));
    let mut stream = Stream::bounded(edit.len(), &storage::Storage::default()).unwrap();
    stream.push(0, &edit).unwrap();
    text::take_queries();
    let abandoned = writer.prepare(stream.finish().unwrap(), 1.).unwrap();
    let missing = text::take_queries();
    assert!(missing.0 == 1 && missing.1 > 0);
    writer.release(abandoned, false);
    let ready = writer.apply(&edit, 1.).unwrap();
    assert_eq!(
        text::take_queries(),
        missing,
        "abandonment must not consume any overflow slots"
    );
    assert_eq!(old.rasterize().unwrap(), old_pixels);
    ready.install(&mut live);
    let mut fresh = Tree::default();
    fresh.upload(&paragraph(value)).unwrap();
    for scale in [1., 1.25, 1.] {
        let pixels = picture(&mut live, scale).rasterize().unwrap();
        assert_eq!(pixels, picture(&mut fresh, scale).rasterize().unwrap());
        assert_ne!(pixels, old_pixels);
        assert_eq!(
            live.frames().collect::<std::collections::BTreeMap<_, _>>(),
            fresh.frames().collect()
        );
        assert_eq!(old.rasterize().unwrap(), old_pixels);
    }
}

#[test]
fn entering_a_funded_row_window_completes_even_unchanged_strikes() {
    let mut writer = Publisher::new(0);
    let mut live = Tree::for_session(0);
    writer
        .apply(
            &scrolling::hit_storage::document(256, true, false, true),
            1.,
        )
        .unwrap()
        .install(&mut live);
    let key = text::StrikeKey::from(live.elements.slots[live.elements.ids[&3]].admitted);
    assert!(!live.layers.text.strikes.dense(key));
    // Only the root's scroll attribute changes. No label record, size, face
    // or glyph changes; relying on reader or refcount deltas alone is wrong.
    let port = block(&[px(1, 320.), px(2, 176.), vec![7, 1]]);
    writer
        .apply(&set(1, 3, port), 1.)
        .unwrap()
        .install(&mut live);
    assert!(live.layers.text.strikes.dense(key));
}

#[test]
fn a_refused_compact_fork_can_retry_without_mutating_the_pinned_generation() {
    let cap = 2 << 20;
    let storage = storage::Storage::with_limits(512 << 20, 1 << 30, 2 * cap);
    let q = &storage.media;
    let mut fonts = text::Catalog::default();
    // Any registered catalog must charge even its bundled strikes.
    fonts.register("local", 400, false, LOBSTER, q).unwrap();
    let mut writer = Publisher::with_storage(0, storage.clone());
    writer.set_fonts(fonts);
    let mut t = Tree::for_session(0);
    writer
        .apply(&upload(&[node(1, 5, text("A"), &[])]), 1.)
        .unwrap()
        .install(&mut t);
    let pin = t.layers.text.strikes.clone();
    let first = frame(&mut t);
    let pixels = first.rasterize().unwrap();
    let one = q.reserve(cap).unwrap();
    let two = q.reserve(2 * cap - q.bytes().0 - 1).unwrap();
    let room = q.bytes().0;
    let edit = set(1, 5, text("ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ"));
    assert_eq!(
        writer.apply(&edit, 1.).err().as_deref(),
        Some(storage::BUSY)
    );
    assert_eq!(q.bytes().0, room);
    assert_eq!(frame(&mut t).rasterize().unwrap(), pixels);
    drop(two);
    assert!(storage.available());
    writer.apply(&edit, 1.).unwrap().install(&mut t);
    assert!(!Arc::ptr_eq(&pin, &t.layers.text.strikes));
    assert_ne!(frame(&mut t).rasterize().unwrap(), pixels);
    assert_eq!(first.rasterize().unwrap(), pixels);
    drop((one, pin, first, t, writer));
    assert_eq!(q.bytes().0, 0);
}

#[test]
fn a_moved_label_selects_its_new_parents_200_or_400_face_unless_overridden() {
    let weight = |name: &str| {
        [19].into_iter()
            .chain((name.len() as u16).to_be_bytes())
            .chain(name.bytes())
            .collect::<Bytes>()
    };
    let label = |local: Option<&str>| {
        block(
            &[text("iiii WW")[2..].to_vec(), vec![40, 1]]
                .into_iter()
                .chain(local.map(weight))
                .collect::<Vec<_>>(),
        )
    };
    let family = block(&[b"\x12\x01\x00\x05local".to_vec(), number(16, 22.)]);
    let storage = storage::Storage::default();
    let mount = |faces: &[(u32, &[u8])], wire: Bytes| {
        let mut p = Publisher::with_storage(0, storage.clone());
        let mut fonts = p.fonts().clone();
        for &(number, bytes) in faces {
            fonts
                .register("local", number, false, bytes, &storage.media)
                .unwrap();
        }
        p.set_fonts(fonts);
        let mut t = Tree::for_session(0);
        p.apply(&wire, 1.).unwrap().install(&mut t);
        (p, t)
    };
    // Cold controls register only a regular face. They never decode a weight name.
    let mono = text::BUNDLED_FONTS[4];
    let [light, regular] = [LOBSTER, mono].map(|bytes| {
        let (_, mut t) = mount(
            &[(400, bytes)],
            upload(&[
                node(1, 4, family.clone(), &[4]),
                node(4, 5, label(None), &[]),
            ]),
        );
        let pixels = frame(&mut t).rasterize().unwrap();
        (pixels, t.layers.frames[t.elements.ids[&4]])
    });
    assert!(light.0 != regular.0);
    assert_ne!(light.1.width, regular.1.width);
    let (mut p, mut t) = mount(
        &[(200, LOBSTER), (400, mono)],
        upload(&[
            node(1, 1, family, &[2, 3]),
            node(2, 4, block(&[weight("regular")]), &[4]),
            node(3, 4, block(&[weight("extra_light")]), &[]),
            node(4, 5, label(None), &[]),
        ]),
    );
    let old = frame(&mut t);
    assert!(old.rasterize().unwrap() == regular.0);
    let key = old.hits.target_at(old.viewport, 2., 2.).unwrap().0;
    let transfer = |left: &[u64], right: &[u64]| {
        patch(
            1,
            1,
            &[edges(1, 1, &[2, 3]), edges(2, 4, left), edges(3, 4, right)],
        )
    };
    for (wire, expected, weight) in [
        (transfer(&[], &[4]), &light, text::Weight::ExtraLight),
        (
            set(4, 5, label(Some("regular"))),
            &regular,
            text::Weight::Regular,
        ),
        (set(4, 5, label(None)), &light, text::Weight::ExtraLight),
        (transfer(&[4], &[]), &regular, text::Weight::Regular),
    ] {
        p.apply(&wire, 1.).unwrap().install(&mut t);
        let s = frame(&mut t);
        assert_eq!(
            t.layers.runs[t.elements.ids[&4]].metrics.face.weight,
            weight
        );
        assert_eq!(t.layers.frames[t.elements.ids[&4]], expected.1);
        assert!(s.rasterize().unwrap() == expected.0);
        let x = expected.1.width - 1.;
        assert_eq!(
            s.hits.target_at(s.viewport, x, 2.),
            Some((key, 4, x.into(), 2.))
        );
        assert!(s.hits.target_at(s.viewport, x + 2., 2.).is_none());
        assert!(old.rasterize().unwrap() == regular.0);
    }
}

#[test]
fn a_synthetic_italic_run_pays_for_ink_beyond_the_advance() {
    let frame = |t: &mut Tree| {
        t.refresh(240., 48., 1.).unwrap();
        t.seal().unwrap()
    };
    const LABEL: &str = "Asset Fonts 123";
    let label = |weight: &str| {
        block(&[
            b"\x12\x01\x00\x05local".to_vec(),
            number(16, 22.),
            [19, 0, weight.len() as u8]
                .into_iter()
                .chain(weight.bytes())
                .collect(),
            b"\x14\x00\x06italic".to_vec(),
            text(LABEL)[2..].to_vec(),
            vec![40, 1],
        ])
    };
    let storage = storage::Storage::default();
    let mut p = Publisher::with_storage(0, storage.clone());
    let mut fonts = p.fonts().clone();
    fonts
        .register("local", 400, false, LOBSTER, &storage.media)
        .unwrap();
    p.set_fonts(fonts);
    let mut t = Tree::for_session(0);
    p.apply(&upload(&[node(1, 5, label("bold"), &[])]), 1.)
        .unwrap()
        .install(&mut t);
    let first = frame(&mut t);
    let old = first.rasterize().unwrap();
    for (weight, synthetic) in [("bold", false), ("semi_bold", true), ("bold", false)] {
        p.apply(&set(1, 5, label(weight)), 1.)
            .unwrap()
            .install(&mut t);
        let s = frame(&mut t);
        let k = t.elements.ids[&1];
        let run = t.layers.runs[k];
        let font = t.layers.text.strike(run).font();
        let (advance, ink) = font.measure_str(LABEL, None);
        let left = (-ink.left).max(0.);
        let width = left + advance.max(ink.right);
        assert_eq!(font.is_embolden(), synthetic);
        assert_eq!(font.skew_x(), if synthetic { -0.25 } else { 0. });
        assert_eq!(
            font.typeface().family_name(),
            if synthetic { "Lobster" } else { "Inter" }
        );
        assert!(width > advance);
        assert_eq!(run.metrics.left, left);
        assert_eq!(run.metrics.width, width);
        assert_eq!(t.layers.frames[k].width, width);
        let hit = |x| {
            s.hits
                .target_at(s.viewport, x, 5.)
                .map(|(_, i, x, y)| (i, x, y))
        };
        let edge = (advance + width) * 0.5;
        assert_eq!(hit(edge), Some((1, f64::from(edge), 5.)));
        assert_eq!(hit(width + 0.01), None);
        let pixels = s.rasterize().unwrap();
        assert_eq!(pixels != old, synthetic);
        if synthetic {
            assert!(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .enumerate()
                    .any(|(i, rgba)| (i % 240) as f32 > advance && rgba[3] != 0)
            );
        }
        assert!(first.rasterize().unwrap() == old);
    }
}

use super::*;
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

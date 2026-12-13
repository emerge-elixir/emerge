use super::*;
use std::time::Instant;

fn attrs(value: Option<&str>) -> Bytes {
    match value {
        Some(s) => block(&[vec![1, 0], text(s)[2..].to_vec()]),
        None => block(&[vec![1, 0]]),
    }
}

fn mount(kind: u8, value: &str) -> (Publisher, Tree, Attachment) {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let wire = upload(&[
        node(1, 3, block(&[px(1, 100.), number(16, 16.)]), &[2, 3]),
        node(2, kind, attrs(Some(value)), &[]),
        node(3, 4, nearby::chip(100., 8., [255, 0, 0], true), &[]),
    ]);
    p.apply(&wire, 1.).unwrap().install(&mut t);
    let k = t.elements.ids[&2];
    let key = Attachment(k, t.elements.slots[k].attachment);
    (p, t, key)
}

fn scene(t: &mut Tree) -> paint::Scene {
    t.refresh(100., 100., 1.).unwrap();
    t.seal().unwrap()
}

fn marker(t: &Tree) -> f32 {
    t.layers.frames[t.elements.ids[&3]].y
}

fn check(s: &paint::Scene, y: f32) {
    let (_, id, u, v) = s.hits.target_at(s.viewport, 2., y + 2.).unwrap();
    assert_eq!((id, u, v), (3, 2., 2.));
    assert_eq!(
        s.rasterize().unwrap().as_chunks::<4>().0[(y as usize + 2) * 100 + 2],
        [255, 0, 0, 255]
    );
}

#[test]
fn a_prepared_editor_replacement_cannot_change_the_current_ink_or_wrap() {
    for (kind, next) in [(10, "abc"), (12, "ab\nc")] {
        for focused in [false, true] {
            let (mut p, mut t, key) = mount(kind, "ab");
            let inbox = editor::Inbox::default();
            if focused {
                inbox.focus(Some(key));
                assert!(inbox.collect(&mut t));
            }
            let first = scene(&mut t);
            let y = marker(&t);
            let pin = first.rasterize().unwrap();
            let field = t.elements.editors[&key.0].input.clone();
            let update = p.apply(&set(2, kind, attrs(Some(next))), 1.).unwrap();
            let undo = p.apply(&set(2, kind, attrs(Some("ab"))), 1.).unwrap();
            // Writer acceptance is neither activation of the new endpoint nor
            // authority to change the current layout or an installed reader.
            let held = scene(&mut t);
            assert!(held.rasterize().unwrap() == pin);
            assert!(Arc::ptr_eq(
                held.navigation.as_ref().unwrap().editor(key).unwrap(),
                &field
            ));
            check(&held, y);
            assert!(
                inbox
                    .append(key, &field, "!", Instant::now(), true, |s| assert_eq!(
                        s,
                        "ab!"
                    ))
                    .unwrap()
            );
            update.install(&mut t);
            assert!(!inbox.collect(&mut t));
            let changed = scene(&mut t);
            assert_eq!(t.elements.editors[&key.0].value, next);
            assert!(!Arc::ptr_eq(
                changed.navigation.as_ref().unwrap().editor(key).unwrap(),
                &field
            ));
            assert!(changed.rasterize().unwrap() != pin);
            assert_eq!(marker(&t), if kind == 10 { y } else { y * 2. });
            check(&changed, marker(&t));
            assert!(first.rasterize().unwrap() == pin);
            check(&first, y);
            undo.install(&mut t);
            let back = scene(&mut t);
            assert!(back.rasterize().unwrap() == pin);
            check(&back, y);
        }
    }
}

#[test]
fn retained_attrs_equal_values_and_delayed_echoes_keep_the_prediction_endpoint() {
    for (kind, tail, full) in [(10, "c", "abc"), (12, "\nc", "ab\nc")] {
        let (mut p, mut t, key) = mount(kind, "a");
        let inbox = editor::Inbox::default();
        let field = t.elements.editors[&key.0].input.clone();
        inbox.focus(Some(key));
        for (part, expect) in [("b", "ab"), (tail, full)] {
            assert!(
                inbox
                    .append(key, &field, part, Instant::now(), true, |s| assert_eq!(
                        s,
                        expect
                    ))
                    .unwrap()
            );
        }
        assert!(inbox.collect(&mut t));
        let predicted = scene(&mut t);
        let pixels = predicted.rasterize().unwrap();
        let y = marker(&t);
        // No attribute block, the same authored value, an older callback and
        // the current callback are four distinct publication inputs.
        for edit in [
            order(2, kind, &[]),
            set(2, kind, attrs(Some("a"))),
            set(2, kind, attrs(Some("ab"))),
            set(2, kind, attrs(Some(full))),
        ] {
            p.apply(&edit, 1.).unwrap().install(&mut t);
            let current = scene(&mut t);
            assert!(Arc::ptr_eq(
                current.navigation.as_ref().unwrap().editor(key).unwrap(),
                &field
            ));
            assert_eq!(t.elements.editors[&key.0].value, full);
            assert!(current.rasterize().unwrap() == pixels);
            check(&current, y);
        }
        assert!(
            inbox
                .append(key, &field, "!", Instant::now(), true, |s| assert_eq!(
                    s,
                    format!("{full}!")
                ))
                .unwrap()
        );
        assert!(inbox.collect(&mut t));
        assert_eq!(t.elements.editors[&key.0].value, format!("{full}!"));
        assert!(predicted.rasterize().unwrap() == pixels);
    }
}

#[test]
fn a_whole_editor_block_without_text_and_an_explicit_empty_string_have_the_same_default() {
    for kind in [10, 12] {
        for focused in [false, true] {
            let (mut p, mut t, key) = mount(kind, "before");
            let field = t.elements.editors[&key.0].input.clone();
            let inbox = editor::Inbox::default();
            if focused {
                inbox.focus(Some(key));
            }
            assert!(
                inbox
                    .append(key, &field, "!", Instant::now(), true, |s| assert_eq!(
                        s,
                        "before!"
                    ))
                    .unwrap()
            );
            assert!(inbox.collect(&mut t));
            let pin = scene(&mut t);
            let native = pin.rasterize().unwrap();
            p.apply(&order(2, kind, &[]), 1.).unwrap().install(&mut t);
            assert!(scene(&mut t).rasterize().unwrap() == native);
            p.apply(&set(2, kind, attrs(None)), 1.)
                .unwrap()
                .install(&mut t);
            let edited = scene(&mut t);
            let (_, mut empty, empty_key) = mount(kind, "");
            if focused {
                inbox.focus(Some(empty_key));
                assert!(inbox.collect(&mut empty));
            }
            assert_eq!(t.elements.editors[&key.0].value, "");
            assert!(edited.rasterize().unwrap() == scene(&mut empty).rasterize().unwrap());

            // Now the authored default is already empty. Omitting content on
            // a real style edit must not erase newly predicted native text.
            let current = t.elements.editors[&key.0].input.clone();
            assert!(
                inbox
                    .append(
                        key,
                        &current,
                        "before!",
                        Instant::now(),
                        true,
                        |s| assert_eq!(s, "before!")
                    )
                    .unwrap()
            );
            assert!(inbox.collect(&mut t));
            let styled = block(&[vec![1, 0], color([30, 40, 50])]);
            p.apply(&set(2, kind, styled), 1.).unwrap().install(&mut t);
            let result = scene(&mut t);
            assert!(Arc::ptr_eq(&current, &t.elements.editors[&key.0].input));
            assert_eq!(t.elements.editors[&key.0].value, "before!");
            assert_eq!(&result.rasterize().unwrap()[..4], &[30, 40, 50, 255]);
            assert!(pin.rasterize().unwrap() == native);
        }
    }
}

#[test]
fn a_single_line_prediction_moves_the_caret_not_the_label_below_it() {
    for fill in [false, true] {
        let input = |value| {
            let content = text(value)[2..].to_vec();
            if fill {
                block(&[vec![1, 0], content])
            } else {
                block(&[px(1, 180.), px(2, 32.), content])
            }
        };
        let wire = |value| {
            upload(&[
                node(1, 3, block(&[px(1, 200.)]), &[2, 3]),
                node(2, 10, input(value), &[]),
                node(3, 5, block(&[text("Peer")[2..].to_vec(), vec![40, 1]]), &[]),
            ])
        };
        let frame = |t: &mut Tree| {
            t.refresh(200., 80., 1.).unwrap();
            t.seal().unwrap()
        };
        let mount = |value| {
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&wire(value), 1.).unwrap().install(&mut t);
            let k = t.elements.ids[&2];
            let key = Attachment(k, t.elements.slots[k].attachment);
            let inbox = editor::Inbox::default();
            inbox.focus(Some(key));
            assert!(inbox.collect(&mut t));
            (p, t, key, inbox)
        };
        let (mut p, mut t, key, inbox) = mount("hello");
        let first = frame(&mut t);
        let endpoint = first.navigation.as_ref().unwrap().editor(key).unwrap();
        let pixels = first.rasterize().unwrap();
        let boxes = |t: &Tree| [1, 2, 3].map(|id| t.layers.frames[t.elements.ids[&id]]);
        let before = boxes(&t);
        assert_eq!(before[1].width, if fill { 200. } else { 180. });
        assert_eq!(before[1].height, before[2].y);
        assert!(
            inbox
                .append(key, endpoint, "!", Instant::now(), true, |s| assert_eq!(
                    s,
                    "hello!"
                ))
                .unwrap()
        );
        assert!(inbox.collect(&mut t));
        let next = frame(&mut t);
        // The new glyph run needs measurement. Fill also changes the
        // preferred width, but neither edit moves a frame or touches Peer.
        let trace = &t.layers.trace;
        assert!(trace.iter().all(|&(pass, id, _)| id != 3 && pass != Place));
        assert!(trace.contains(&(Measure, 2, Outputs::Both)));
        assert_eq!(trace.contains(&(Measure, 1, Outputs::Both)), fill);
        assert!(trace.contains(&(Compose, 2, Outputs::Draw)));
        assert_eq!(boxes(&t), before);
        let changed = next.rasterize().unwrap();
        assert_ne!(pixels, changed);
        let peer = before[2].y.ceil() as usize * 200 * 4;
        assert!(pixels[peer..] == changed[peer..]);
        for (s, index) in [(&first, 5), (&next, 6)] {
            let hit = s.hits.target_at(s.viewport, 1., before[2].y + 1.).unwrap();
            assert_eq!((hit.1, hit.2, hit.3), (3, 1., 1.));
            assert!(
                matches!(s.navigation.as_ref().unwrap().pick(key,[179.,5.],false,false),Some(editor::Pick::Caret(i,false)) if i==index)
            );
        }
        let (_, mut cold, _, _) = mount("hello!");
        assert_eq!(frame(&mut cold).rasterize().unwrap(), changed);
        assert!(frame(&mut t).same_drawing(&next));
        assert!(t.layers.trace.is_empty());
        p.apply(&set(2, 10, input("hello!")), 1.)
            .unwrap()
            .install(&mut t);
        let echo = frame(&mut t);
        assert!(Arc::ptr_eq(
            echo.navigation.as_ref().unwrap().editor(key).unwrap(),
            endpoint
        ));
        assert_eq!(echo.rasterize().unwrap(), changed);
        assert_eq!(first.rasterize().unwrap(), pixels);
    }
}

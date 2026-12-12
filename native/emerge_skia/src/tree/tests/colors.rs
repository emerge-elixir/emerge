use super::*;

fn named(name: &str) -> Bytes {
    [12, 0, 2, 0, name.len() as u8]
        .into_iter()
        .chain(name.bytes())
        .collect()
}

fn swatch(background: Bytes, straight: u32, pixel: [u8; 4]) {
    let attrs = block(&[px(1, 2.), px(2, 2.), background]);
    let mut r = Raster::default();
    r.tree.upload(&upload(&[node(1, 4, attrs, &[])])).unwrap();
    assert_eq!(r.draw(2., 2., 1.).unwrap(), pixel.repeat(4));
    let k = r.tree.elements.ids[&1];
    assert_eq!(r.tree.elements.attrs[k].background, Some(straight));
}

#[test]
fn named_backgrounds_keep_their_rgba_bytes_through_rasterization() {
    for (name, rgba) in [
        ("white", 0xffffffffu32),
        ("black", 0x000000ff),
        ("red", 0xff0000ff),
        ("green", 0x00ff00ff),
        ("blue", 0x0000ffff),
        ("cyan", 0x00ffffff),
        ("magenta", 0xff00ffff),
        ("yellow", 0xffff00ff),
        ("orange", 0xffa500ff),
        ("purple", 0x800080ff),
        ("pink", 0xffc0cbff),
        ("navy", 0x000080ff),
        ("teal", 0x008080ff),
        ("gray", 0x808080ff),
        ("grey", 0x808080ff),
    ] {
        swatch(named(name), rgba, rgba.to_be_bytes());
    }
}

#[test]
fn only_the_raster_premultiplies_the_straight_rgba_declaration() {
    swatch(color([255, 128, 64]), 0xff8040ff, [255, 128, 64, 255]);
    swatch(
        vec![12, 0, 1, 255, 128, 64, 200],
        0xff8040c8,
        [200, 100, 50, 200],
    );
}

#[test]
fn a_bad_name_cannot_replace_the_installed_sky_swatch() {
    let attrs = |name| block(&[px(1, 2.), px(2, 2.), named(name), vec![40, 1]]);
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[node(1, 4, attrs("sky"), &[])]))
        .unwrap();
    let accepted = r.tree.encode();
    assert_eq!(r.draw(2., 2., 1.).unwrap(), [0, 188, 255, 255].repeat(4));
    assert_eq!(
        r.tree.patch(&set(1, 4, attrs("unknown"))).unwrap_err(),
        "unsupported named color unknown"
    );
    assert_eq!(r.tree.encode(), accepted);
    assert_eq!(r.draw(2., 2., 1.).unwrap(), [0, 188, 255, 255].repeat(4));
    assert_eq!(r.hit_at(1., 1.), Some((1, 1., 1.)));
    r.tree.patch(&set(1, 4, attrs("transparent"))).unwrap();
    assert_eq!(r.draw(2., 2., 1.).unwrap(), [0; 16]);
}

fn assert_paint_only(t: &Tree) {
    assert!(
        !t.layers
            .trace
            .iter()
            .any(|(pass, _, _)| matches!(pass, Measure | Flow | Place | Reflow)),
        "{:?}",
        t.layers.trace
    );
}

#[test]
fn ordinary_nearby_and_wrapped_labels_inherit_each_color_without_new_layout() {
    use std::time::{Duration, Instant};
    let start = Instant::now();
    let ink = |red, blue| vec![17, 1, red, 0, blue, 255];
    let policy = motion::keyframes(
        &[block(&[ink(255, 0)]), block(&[ink(0, 255)])],
        100.,
        "linear",
        &[1],
    );
    for (front, wrapped) in [(false, false), (true, false), (false, true)] {
        let doc = |paint| {
            let fields = block(&[px(1, 160.), px(2, 64.), paint]);
            let root = if front {
                nearby::mounted(node(1, 4, fields, &[]), &[(6, 2)])
            } else {
                node(1, 4, fields, &[2])
            };
            if wrapped {
                upload(&[
                    root,
                    node(2, 7, block(&[px(1, 84.)]), &[3]),
                    node(3, 5, text("Inherited ink"), &[]),
                ])
            } else {
                upload(&[root, node(2, 5, text("Inherited"), &[])])
            }
        };
        let mut t = Tree::for_session(0);
        Publisher::new(0)
            .apply(&doc(policy.clone()), 1.)
            .unwrap()
            .install_at(&mut t, start);
        t.refresh(160., 64., 1.).unwrap();
        let first = t.seal().unwrap();
        t.motion_endpoints().observe(start);
        let initial = first.rasterize().unwrap();
        let layout = t.frames().collect::<Vec<_>>();
        let key = t.elements.ids[&2];
        let spans = t.layers.paragraphs.fragments(key).to_vec();
        if wrapped {
            assert!(spans.first().unwrap().baseline[1] < spans.last().unwrap().baseline[1]);
        }
        for (ms, r, b) in [(25, 191, 64), (50, 128, 128), (75, 64, 191), (100, 255, 0)] {
            t.sample_motion(start + Duration::from_millis(ms));
            t.refresh(160., 64., 1.).unwrap();
            assert!(t.motion_active());
            assert_paint_only(&t);
            assert!(t.frames().eq(layout.iter().copied()));
            assert_eq!(t.layers.paragraphs.fragments(key), spans);
            let got = t.seal().unwrap().rasterize().unwrap();
            let mut plain = Raster::default();
            plain.tree.upload(&doc(ink(r, b))).unwrap();
            assert!(
                got == plain.draw(160., 64., 1.).unwrap(),
                "{front} {wrapped} {ms}"
            );
            assert_eq!(got == initial, ms == 100);
        }
        assert!(first.rasterize().unwrap() == initial);
    }
}

#[test]
fn changing_only_the_middle_stop_repaints_text_without_measuring_it() {
    for tag in [12, 17] {
        let attrs = |middle| {
            let mut field =
                motion::materials::gradient(&[[255, 0, 0, 255], middle, [0, 0, 255, 255]], 0.);
            field[0] = tag;
            if tag == 12 {
                field.insert(1, 0);
            }
            block(&[field, text("Hello")[2..].to_vec()])
        };
        let mut r = Raster::default();
        let green = [0, 255, 0, 255];
        r.tree
            .upload(&upload(&[node(1, 5, attrs(green), &[])]))
            .unwrap();
        let initial = draw(&mut r).to_vec();
        let rect = bounds(&r, 1);
        for middle in [[255; 4], green] {
            r.tree.patch(&set(1, 5, attrs(middle))).unwrap();
            let painted = draw(&mut r).to_vec();
            assert_eq!(initial == painted, middle == green);
            assert_eq!(bounds(&r, 1), rect);
            assert_paint_only(&r.tree);
            check_fresh(&r);
            let accepted = r.tree.encode();
            assert!(r.tree.patch(&set(1, 5, block(&[vec![12, 1]]))).is_err());
            assert_eq!(r.tree.encode(), accepted);
            assert!(draw(&mut r) == painted);
            assert_paint_only(&r.tree);
        }
    }
}

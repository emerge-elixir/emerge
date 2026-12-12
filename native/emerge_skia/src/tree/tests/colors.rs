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

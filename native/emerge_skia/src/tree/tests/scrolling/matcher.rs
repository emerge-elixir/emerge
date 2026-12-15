use super::*;
use interaction::Actions;

#[test]
fn moving_rotated_scrollports_preserve_exact_element_and_port_coordinates() {
    let chip = |w, h, angle| {
        block(&[
            px(1, w),
            px(2, h),
            number(33, angle),
            [13, 0].into_iter().chain(3.25f64.to_be_bytes()).collect(),
            vec![40, 1],
            vec![42, 1],
            vec![43, 1],
            vec![45, 1],
            color([90, 120, 160]),
        ])
    };
    let port = |w, h, angle| block(&[px(1, w), px(2, h), vec![7, 1], number(33, angle)]);
    let doc = upload(&[
        node(1, 3, port(110., 85., 13.125), &[2, 3, 4]),
        node(2, 4, chip(90., 20., 0.), &[]),
        node(3, 3, port(91., 49., -18.75), &[5, 6, 7]),
        node(4, 4, chip(80., 100., -4.), &[]),
        node(5, 4, chip(75., 14., 4.5), &[]),
        mounted(node(6, 4, chip(90., 22., 0.), &[]), &[(3, 8)]),
        node(7, 4, chip(77., 88., 44.12), &[]),
        node(8, 4, chip(9., 11., 33.333), &[]),
    ]);
    let mut t = Tree::for_session(0);
    Publisher::new(0).apply(&doc, 1.).unwrap().install(&mut t);
    let seal = |t: &mut Tree| {
        t.refresh(160., 160., 1.).unwrap();
        t.seal().unwrap()
    };
    let sample = |s: &Scene| {
        let (x, y) = (66.375, 6.125);
        let l = s.hits.listener_at(s.viewport, x, y).unwrap();
        for mask in [!Actions::STYLE, Actions::MOUSE_UP, Actions::HOVER] {
            let mouse = s.hits.match_at(s.viewport, x, y, mask).unwrap();
            assert_eq!((mouse.key, mouse.local), (l.key, l.local));
        }
        let (p, axis) = s.hits.region_at(s.viewport, x, y).unwrap();
        assert!(axis.is_none());
        (
            l.id,
            l.local.map(f64::to_bits),
            p.id,
            p.point(x, y).map(f32::to_bits),
        )
    };
    // Frozen from the preceding plane interpreter. Translating an already
    // rounded inverse selected the right row but missed its y by 1 f32 ulp.
    let first = seal(&mut t);
    let before = (
        2,
        [4633333970543575040, 4616743822381023232],
        1,
        [1114064277, 1083162718],
    );
    assert_eq!(sample(&first), before);
    for id in [1, 3] {
        assert!(set_input(&mut t, id, [0., 0.12], 1, None));
    }
    assert_eq!(
        sample(&seal(&mut t)),
        (
            5,
            [4634405289469149184, 4619359952459268096],
            3,
            [1116049795, 1101067699]
        )
    );
    assert_eq!(sample(&first), before);
}

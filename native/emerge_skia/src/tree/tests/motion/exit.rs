//! An exit is a declaration, not a regular track with a different tag. A
//! detached tree has no presented removal from which to start a clock.
use super::*;
mod identity;
use crate::tree::tests::attribute_table::{record, table};

fn exit(mut spec: Bytes) -> Bytes {
    spec[0] = 67;
    spec
}
fn fade() -> Bytes {
    exit(scalar_spec(35, &[1., 0.], 180., "linear", &[0]))
}
fn bar(policies: &[Bytes]) -> Bytes {
    let mut fields = vec![px(1, 20.), px(2, 10.), color([255, 0, 0]), vec![40, 1]];
    fields.extend_from_slice(policies);
    block(&fields)
}
fn strip(table_wire: bool, attrs: Bytes) -> Bytes {
    let row = block(&[px(1, 80.), px(2, 10.)]);
    let peer = block(&[vec![1, 0], px(2, 10.), color([0, 0, 255]), vec![40, 1]]);
    if table_wire {
        table(
            0,
            1,
            &[(1, row), (4, attrs), (4, peer)],
            &[
                record(1, 0, 1, &[2, 3]),
                record(2, 1, 4, &[]),
                record(3, 2, 4, &[]),
            ],
        )
    } else {
        upload(&[
            node(1, 1, row, &[2, 3]),
            node(2, 4, attrs, &[]),
            node(3, 4, peer, &[]),
        ])
    }
}
fn set_bar(shared: bool, attrs: Bytes) -> Bytes {
    if shared {
        table(2, 2, &[(4, attrs)], &[record(2, 0, 4, &[])])
    } else {
        set(2, 4, attrs)
    }
}
fn check_strip(t: &mut Tree, width: usize) {
    t.refresh(80., 10., 1.).unwrap();
    let s = t.seal().unwrap();
    let data = s.rasterize().unwrap();
    for x in 0..80 {
        let (ink, id, origin) = if x < width {
            ([255, 0, 0, 255], 2, 0)
        } else {
            ([0, 0, 255, 255], 3, width)
        };
        assert_eq!(&data[4 * x..4 * x + 4], &ink);
        assert_eq!(
            s.hits
                .target_at(s.viewport, x as f32 + 0.5, 2.)
                .map(|(_, i, u, v)| (i, u, v)),
            Some((id, (x - origin) as f64 + 0.5, 2.))
        );
    }
    assert!(!t.motion_active());
}
#[test]
fn detached_exit_preserves_ordinary_allocation_or_regular_frame_zero() {
    let width = exit(keyframes(
        &[block(&[px(1, 10.)]), block(&[vec![1, 0]])],
        120.,
        "linear",
        &[0],
    ));
    let regular = keyframes(
        &[block(&[px(1, 8.)]), block(&[px(1, 32.)])],
        100.,
        "linear",
        &[0],
    );
    for shared in [false, true] {
        let mut d = Tree::default();
        let wire = strip(shared, bar(std::slice::from_ref(&width)));
        d.upload(&wire).unwrap();
        assert_eq!(d.encode(), wire);
        check_strip(&mut d, 20);
        for fields in [vec![fade(), regular.clone()], vec![regular.clone(), fade()]] {
            d.patch(&set_bar(shared, bar(&fields))).unwrap();
            check_strip(&mut d, 8);
        }
        d.patch(&set_bar(shared, bar(&[]))).unwrap();
        check_strip(&mut d, 20);
        d.patch(&order(1, 1, &[3])).unwrap();
        check_strip(&mut d, 0);
    }
}
#[test]
fn exit_is_checked_on_the_final_root_not_the_sparse_patch_target() {
    for shared in [false, true] {
        let mut d = Tree::default();
        d.upload(&strip(shared, bar(&[]))).unwrap();
        d.patch(&set_bar(shared, bar(&[fade()]))).unwrap();
        check_strip(&mut d, 20);
        let saved = d.encode();
        // Promote the existing child without resending the declaration that contains tag 67.
        assert!(
            d.patch(&patch(1, 2, &[edges(2, 4, &[])]))
                .unwrap_err()
                .contains("viewport root")
        );
        assert_eq!(d.encode(), saved);
        check_strip(&mut d, 20);
    }
}
#[test]
fn both_ingresses_refuse_malformed_exit_without_disturbing_the_accepted_tree() {
    let rows =
        |a: Bytes, b: Bytes| exit(keyframes(&[block(&[a]), block(&[b])], 120., "linear", &[0]));
    let malformed = [
        vec![fade(), fade()],
        vec![rows(number(35, 0.), number(31, 12.))],
        vec![rows(px(1, 12.), vec![1, 4, 0, 1])],
        vec![rows(number(32, 0.), number(32, f64::NAN))],
        vec![rows(px(1, 12.), number(1, 2.))],
        vec![exit(scalar_spec(
            35,
            &[1., 0.],
            180.,
            "linear",
            &[2, 0, 0, 0, 1],
        ))],
        vec![exit(scalar_spec(35, &[1., 0.], 180., "linear", &[1]))],
        vec![exit(scalar_spec(35, &[1., 0.], 180., "linear", &[0, 0]))],
        vec![exit(scalar_spec(35, &[1., 0.], 0., "linear", &[0]))],
    ];
    for shared in [false, true] {
        let before = strip(shared, bar(&[]));
        let mut d = Tree::default();
        d.upload(&before).unwrap();
        let mut p = Publisher::new(0);
        let mut live = Tree::for_session(0);
        p.apply(&before, 1.).unwrap().install(&mut live);
        for fields in &malformed {
            for wire in [
                set_bar(shared, bar(fields)),
                at(strip(shared, bar(fields)), 1),
            ] {
                let error = d.patch(&wire).unwrap_err();
                assert!(!error.contains("live animate_exit"));
                assert_eq!(p.apply(&wire, 1.).err().unwrap(), error);
                assert_eq!(d.encode(), before);
            }
        }
        let good = set_bar(shared, bar(&[fade()]));
        d.patch(&good).unwrap();
        assert_eq!(
            p.apply(&good, 1.).err().unwrap(),
            "live animate_exit is unsupported"
        );
        check_strip(&mut live, 20);
    }
}

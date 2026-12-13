use super::*;

fn reject_same_pixels(r: &mut Raster) {
    let old = r.pixels().to_vec();
    let err = r
        .prepare(200., 20., 1.)
        .unwrap()
        .submit(|candidate, _| {
            assert_eq!(candidate, old);
            Err("not installed".into())
        })
        .unwrap_err();
    assert_eq!(err, "not installed");
    assert_eq!(r.pixels(), old);
}

#[test]
fn a_moving_boundary_publishes_changes_to_click_eligibility_even_at_equal_pixels() {
    let first = |click| {
        block(&[
            vec![1, 0],
            px(2, 20.),
            color([255, 0, 0]),
            vec![40, click],
            keyframes(
                &[block(&[px(1, 40.)]), block(&[vec![1, 0]])],
                1000.,
                "linear",
                &[0],
            ),
        ])
    };
    let second = |click| block(&[vec![1, 0], px(2, 20.), color([0, 0, 255]), vec![40, click]]);
    let doc = upload(&[
        node(1, 1, block(&[px(1, 200.), px(2, 20.)]), &[2, 3]),
        node(2, 4, first(1), &[]),
        node(3, 4, second(0), &[]),
    ]);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut p = Publisher::new(0);
    let mut r = Raster::with_tree(Tree::for_session(0));
    p.apply(&doc, 1.).unwrap().install_at(&mut r.tree, start);
    let show = |r: &mut Raster, ms, edge: f32, left: bool, right: bool| {
        r.tree.sample_motion(at(ms));
        r.draw(200., 20., 1.).unwrap();
        r.tree.motion_endpoints().observe(at(ms));
        assert_eq!(bounds(r, 3).x, edge);
        assert_eq!(
            r.hit_at(edge - 1., 3.),
            left.then_some((2, f64::from(edge - 1.), 3.))
        );
        assert_eq!(r.hit_at(edge + 1., 3.), right.then_some((3, 1., 3.)));
    };
    show(&mut r, 0, 40., true, false);
    let key = r.target_at(3., 3.).unwrap().0;
    for (ms, edge) in [(250, 55.), (500, 70.), (750, 85.)] {
        show(&mut r, ms, edge, true, false);
        assert!(r.has_target(key));
    }
    let old = r.pixels().to_vec();
    p.apply(&set(2, 4, first(0)), 1.)
        .unwrap()
        .install_at(&mut r.tree, at(750));
    reject_same_pixels(&mut r);
    assert!(r.has_target(key));
    assert_eq!(r.hit_at(84., 3.), Some((2, 84., 3.)));
    show(&mut r, 750, 85., false, false);
    assert!(!r.has_target(key));
    assert_eq!(r.pixels(), old);
    p.apply(&set(3, 4, second(1)), 1.)
        .unwrap()
        .install_at(&mut r.tree, at(750));
    show(&mut r, 750, 85., false, true);
    assert_eq!(r.pixels(), old);
    show(&mut r, 900, 94., false, true);
    show(&mut r, 1000, 100., false, true);
    assert!(!r.tree.motion_active());
}

#[test]
fn focus_and_a_passive_front_mount_change_only_the_installed_click_region() {
    use interaction::styles::{Inbox, Selection};
    let doc = |front| {
        let host = node(1, 4, nearby::chip(200., 20., [255, 0, 0], false), &[2]);
        let button = node(
            2,
            4,
            block(&[
                px(1, 20.),
                px(2, 20.),
                vec![40, 1],
                state(59, &[number(31, 40.)]),
            ]),
            &[],
        );
        if front {
            upload(&[
                nearby::mounted(host, &[(6, 3)]),
                button,
                node(3, 4, block(&[px(1, 60.), px(2, 20.)]), &[]),
            ])
        } else {
            upload(&[host, button])
        }
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let seal = |t: &mut Tree| {
        t.refresh(200., 20., 1.).unwrap();
        t.seal().unwrap()
    };
    p.apply(&doc(false), 1.).unwrap().install(&mut t);
    let mut installed = seal(&mut t);
    let pixels = installed.rasterize().unwrap();
    let key = installed
        .hits
        .target_at(installed.viewport, 3., 4.)
        .unwrap()
        .0;
    let inbox = Inbox::default();
    let check = |s: &paint::Scene, x: Option<f32>| {
        for at in [3., 43.] {
            assert_eq!(
                s.hits.target_at(s.viewport, at, 4.),
                (Some(at) == x).then_some((key, 2, 3., 4.))
            );
        }
        assert!(s.rasterize().unwrap() == pixels);
    };
    check(&installed, Some(3.));
    for focus in [Some(key), None] {
        assert!(inbox.post(&Selection {
            focus,
            ..Default::default()
        }));
        assert!(inbox.collect(&mut t, false));
        let x = if focus.is_some() { 43. } else { 3. };
        installed = seal(&mut t);
        check(&installed, Some(x));
        for front in [true, false] {
            p.apply(&at(doc(front), 1), 1.).unwrap().install(&mut t);
            inbox.collect(&mut t, true);
            // Topology growth may replace the writer workspace. The installed
            // route is the sealed reader, not the writer's current hit buffer.
            let candidate = seal(&mut t);
            check(&candidate, (!front).then_some(x));
            drop(candidate);
            check(&installed, front.then_some(x));
            installed = seal(&mut t);
            check(&installed, (!front).then_some(x));
        }
    }
}

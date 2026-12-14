use super::*;

#[derive(Clone, Copy, Debug)]
enum Detour {
    Refused,
    Coalesced,
    Discarded,
    Retry,
    Redirect,
    Displayed,
}

#[test]
fn a_size_detour_uses_only_displayed_sources_without_restarting_regular_paint() {
    use Detour::*;
    for axis in [1, 2] {
        for path in [Refused, Coalesced, Discarded, Retry, Redirect, Displayed] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let attrs = |size| {
                owner(
                    axis,
                    size,
                    Some(scalar_spec(35, &[0., 1.], 1000., "linear", &[0])),
                    true,
                    false,
                )
            };
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            let apply = |p: &mut Publisher, t: &mut Tree, goal, ms| {
                p.apply(&set(2, 4, attrs(goal)), 1.)
                    .unwrap()
                    .install_at(t, at(ms))
            };
            let show = |t: &mut Tree, ms, size, alpha| {
                let s = sample(t, axis, at(ms), size, alpha);
                present(t, &s, at(ms));
                s
            };
            p.apply(&scene(axis, attrs(20.)), 1.)
                .unwrap()
                .install_at(&mut t, start);
            show(&mut t, 0, 20., 0);
            apply(&mut p, &mut t, 60., 0);
            show(&mut t, 0, 20., 0);
            let a = show(&mut t, 200, 30., 51);
            let pinned = a.rasterize().unwrap();
            if matches!(path, Refused) {
                assert!(p.apply(&set(2, 4, attrs(f64::NAN)), 1.).is_err());
                apply(&mut p, &mut t, 60., 600);
                show(&mut t, 600, 50., 153);
                show(&mut t, 800, 60., 204);
                show(&mut t, 1000, 60., 255);
            } else {
                apply(&mut p, &mut t, 70., 400);
                match path {
                    Displayed => {
                        show(&mut t, 400, 30., 102);
                        show(&mut t, 600, 40., 153);
                    }
                    Coalesced => (),
                    _ => drop(sample(&mut t, axis, at(400), 30., 102)),
                }
                let goal = match path {
                    Retry => 70.,
                    Redirect => 50.,
                    _ => 60.,
                };
                if !matches!(path, Retry) {
                    apply(&mut p, &mut t, goal, 600);
                }
                // A successfully accepted new goal takes its own interval, even
                // on reversal. Merely retrying B starts it at the first display.
                let source = if matches!(path, Displayed) { 40. } else { 30. };
                show(&mut t, 600, source, 153);
                show(&mut t, 1000, (source + goal as f32) * 0.5, 255);
                drop(sample(&mut t, axis, at(1400), goal as f32, 255));
                assert!(t.motion_active());
                show(&mut t, 1400, goal as f32, 255);
            }
            assert!(!t.motion_active(), "{path:?}");
            assert!(a.rasterize().unwrap() == pinned);
            let (x, y) = if axis == 1 { (32., 2.) } else { (2., 32.) };
            assert_eq!(a.hits.target_at(a.viewport, x, y).unwrap().1, 3);
        }
    }
}

#[test]
fn a_late_ink_receipt_covers_only_its_own_replacement_while_size_keeps_running() {
    for axis in [1, 2] {
        for displayed in [false, true] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let attrs = |size, duration| {
                owner(
                    axis,
                    size,
                    Some(scalar_spec(35, &[0., 1.], duration, "linear", &[0])),
                    true,
                    false,
                )
            };
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&scene(axis, attrs(20., 1000.)), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let edit = |p: &mut Publisher, t: &mut Tree, ts, duration| {
                p.apply(&set(2, 4, attrs(60., duration)), 1.)
                    .unwrap()
                    .install_at(t, at(ts))
            };
            let show = |t: &mut Tree, ms, size, alpha| {
                let s = sample(t, axis, at(ms), size, alpha);
                present(t, &s, at(ms));
            };
            show(&mut t, 0, 20., 0);
            edit(&mut p, &mut t, 0, 1000.);
            show(&mut t, 0, 20., 0);
            show(&mut t, 200, 30., 51);
            edit(&mut p, &mut t, 300, 2000.);
            let b = sample(&mut t, axis, at(300), 35., 0);
            let claim = t.motion_endpoints();
            edit(&mut p, &mut t, 400, 3000.);
            drop(sample(&mut t, axis, at(400), 40., 0));
            if displayed {
                b.size_frame.observe(at(450));
                claim.observe(at(450));
            }
            edit(&mut p, &mut t, 600, 1000.);
            show(&mut t, 600, 50., if displayed { 0 } else { 153 });
            show(&mut t, 800, 60., if displayed { 51 } else { 204 });
            if displayed {
                show(&mut t, 1600, 60., 255);
            } else {
                edit(&mut p, &mut t, 800, 2000.);
                drop(sample(&mut t, axis, at(800), 60., 0));
                // B's old claim cannot commit the second detour to the same table.
                claim.observe(at(850));
                edit(&mut p, &mut t, 1000, 1000.);
                show(&mut t, 1000, 60., 255);
            }
            assert!(!t.motion_active());
        }
    }
}

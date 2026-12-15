use super::*;
use std::time::{Duration, Instant};

fn card(name: &str, background: bool) -> Bytes {
    let art = if background {
        [&[12, 2][..], &path(name)[1..], &[0]].concat()
    } else {
        path(name)
    };
    block(&[
        px(1, 80.),
        px(2, 40.),
        art,
        vec![40, 1],
        [vec![13, 0], 12f64.to_be_bytes().to_vec()].concat(),
    ])
}
fn scene(t: &mut Tree) -> Scene {
    t.refresh(160., 40., 1.).unwrap();
    t.seal().unwrap()
}
fn pixel(data: &[u8], x: usize, y: usize) -> [u8; 4] {
    data[(160 * y + x) * 4..][..4].try_into().unwrap()
}

#[test]
fn queued_and_open_images_reveal_dots_once_without_changing_slots_or_pinned_scenes() {
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let due = start + Duration::from_millis(100);
    let wire = upload(&[
        node(1, 1, block(&[px(1, 160.), px(2, 40.)]), &[2, 3]),
        node(2, 9, card(WIDE, false), &[]),
        node(3, 4, card("missing.png", true), &[]),
    ]);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
    let (first, req) = t.next_image().unwrap();
    assert_eq!(t.sample_indicators(start), (false, Some(due)));
    let early = scene(&mut t);
    let route = |s: &Scene, x| {
        s.hits
            .target_at(s.viewport, x, 20.)
            .map(|(_, id, u, v)| (id, u, v))
    };
    assert_eq!(route(&early, 40.), Some((2, 40., 20.)));
    assert_eq!(route(&early, 120.), Some((3, 40., 20.)));
    assert_eq!(
        t.sample_indicators(due - Duration::from_nanos(1)),
        (false, Some(due))
    );
    assert_eq!(t.sample_indicators(due), (true, None));
    let loading = scene(&mut t);
    assert!(
        t.layers
            .trace
            .iter()
            .all(|&(pass, _, out)| pass == Compose && out == Outputs::Draw)
    );
    let dots = loading.rasterize().unwrap();
    assert!(!t.motion_active());
    assert!(dots.as_chunks::<4>().0.iter().enumerate().all(|(i, rgba)| {
        rgba[3] == 0 || ((28..52).contains(&(i % 80)) && (8..32).contains(&(i / 160)))
    }));
    for x in [40, 120] {
        assert_eq!(route(&loading, x as f32), route(&early, x as f32));
        for dx in [-8, 0, 8] {
            assert_eq!(pixel(&dots, (x + dx) as usize, 20)[3], 220);
        }
        assert_eq!(pixel(&dots, x as usize, 4), [0; 4]);
    }
    assert_eq!(
        t.sample_indicators(due + Duration::from_secs(2)),
        (false, None)
    );
    let mut l = loader();
    assert!(l.fulfill(req, |s| t.complete_image(&first, s)));
    load(&mut t, &mut l);
    let done = scene(&mut t).rasterize().unwrap();
    assert_eq!(pixel(&done, 10, 20), [255, 0, 0, 255]);
    assert_eq!(pixel(&done, 80, 0), [0; 4]); // rounded background self-clip
    assert_eq!(pixel(&done, 120, 3), [254, 242, 242, 255]);
    assert_eq!(loading.rasterize().unwrap(), dots);
    assert!(early.rasterize().unwrap().iter().all(|&b| b == 0));
}

#[test]
fn superseding_a_slow_open_restarts_grace_and_withdrawal_cancels_the_wake() {
    let start = Instant::now();
    let ms = |n| start + Duration::from_millis(n);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&upload(&[node(1, 9, card(WIDE, false), &[])]), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let (stale, _) = t.next_image().unwrap();
    assert_eq!(t.sample_indicators(start), (false, Some(ms(100))));
    assert_eq!(t.sample_indicators(ms(100)), (true, None));
    assert_eq!(pixel(&scene(&mut t).rasterize().unwrap(), 40, 20)[3], 220);
    p.apply(&set(1, 9, card(GRID, false)), 1.)
        .unwrap()
        .install_at(&mut t, ms(101));
    assert_eq!(t.sample_indicators(ms(101)), (true, Some(ms(201))));
    assert!(!t.complete_image(&stale, Source::Failed));
    assert!(scene(&mut t).rasterize().unwrap().iter().all(|&b| b == 0));
    let (current, _) = t.next_image().unwrap();
    assert_eq!(t.sample_indicators(ms(200)), (false, Some(ms(201))));
    p.apply(&patch(1, 0, &[]), 1.)
        .unwrap()
        .install_at(&mut t, ms(200));
    assert_eq!(t.sample_indicators(ms(200)), (false, None));
    assert!(!t.complete_image(&current, Source::Failed));
    assert_eq!(t.sample_indicators(ms(201)), (false, None));
}

#[test]
fn a_cut_keeps_only_the_displayed_indicator_and_never_opens_for_the_ghost() {
    for show in [false, true] {
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let start = Instant::now();
        let mut fade = motion::scalar_spec(35, &[1., 0.], 500., "linear", &[0]);
        fade[0] = 67;
        let wire = upload(&[
            node(1, 1, block(&[px(1, 160.), px(2, 40.)]), &[2]),
            node(2, 4, block(&[px(1, 80.), px(2, 40.), fade]), &[3]),
            node(3, 9, card(WIDE, false), &[]),
        ]);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
        let (ticket, _) = t.next_image().unwrap();
        let (_, due) = t.sample_indicators(start);
        let due = due.unwrap();
        let silent = scene(&mut t);
        assert_eq!(t.sample_indicators(due), (true, None));
        let dots = scene(&mut t);
        let shown = if show { dots } else { silent };
        let old = shown.hits.target_at(shown.viewport, 40., 20.).unwrap().0;
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, due);
        assert!(!t.complete_image(&ticket, Source::Failed));
        assert!(!t.needs_images());
        assert_eq!(
            t.sample_indicators(due + Duration::from_secs(1)),
            (false, None)
        );
        let ghost = scene(&mut t);
        assert!(!ghost.hits.has_target(old));
        let result = ghost.rasterize().unwrap();
        assert_eq!(pixel(&result, 40, 20)[3], if show { 220 } else { 0 });
        assert_eq!(result, shown.rasterize().unwrap());
    }
}

#[test]
fn a_fast_open_skips_the_dots_and_refresh_keeps_the_bound_art_in_fixed_and_fill_slots() {
    for (width, height) in [(px(1, 80.), px(2, 40.)), (vec![1, 0], vec![2, 0])] {
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        let due = start + Duration::from_millis(100);
        let wire = upload(&[
            node(1, 1, block(&[vec![1, 0], vec![2, 0]]), &[2, 3]),
            node(2, 9, block(&[width, height, path(WIDE), vec![40, 1]]), &[]),
            node(
                3,
                4,
                block(&[vec![1, 0], px(2, 20.), color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ]);
        Publisher::new(0)
            .apply(&wire, 1.)
            .unwrap()
            .install_at(&mut t, start);
        assert_eq!(t.sample_indicators(start), (false, Some(due)));
        let check = |s: Scene, expected| {
            let pixels = s.rasterize().unwrap();
            assert_eq!(pixel(&pixels, 40, 20), expected);
            assert_eq!(pixel(&pixels, 80, 5), [0, 0, 255, 255]);
            assert_eq!(s.hits.target_at(s.viewport, 79., 5.).unwrap().1, 2);
            assert_eq!(s.hits.target_at(s.viewport, 80., 5.).unwrap().1, 3);
        };
        check(scene(&mut t), [0; 4]);
        load(&mut t, &mut loader());
        assert_eq!(t.sample_indicators(due), (false, None));
        check(scene(&mut t), [255, 0, 0, 255]);
        t.refresh_images();
        let _held = t.next_image().unwrap();
        assert_eq!(t.sample_indicators(due), (false, None));
        assert_eq!(
            t.sample_indicators(due + Duration::from_secs(3)),
            (false, None)
        );
        check(scene(&mut t), [255, 0, 0, 255]);
    }
}

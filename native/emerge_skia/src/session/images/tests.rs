use super::*;

#[test]
fn shutdown_with_a_completed_unacknowledged_ticket_does_not_bind_or_deadlock() {
    for name in [
        "test_assets/single_axis_wide.png",
        "test_assets/single_axis_wide.svg",
    ] {
        let mut tree = Tree::default();
        tree.upload(&crate::tree::image_fixture(name)).unwrap();
        let signal = Signal::default();
        let w = Worker::start(signal.clone(), move |request, _, publish| {
            let mut loader = Loader::new(crate::raster_assets::Settings {
                sources: vec![format!("{}/../../priv", env!("CARGO_MANIFEST_DIR"))],
                ..Default::default()
            })
            .unwrap();
            loader.fulfill(request, |s| {
                assert!(matches!(s, Source::Ready(_) | Source::Picture(_)));
                assert!(!publish(s));
                false
            });
        })
        .unwrap();
        w.jobs
            .try_send((tree.next_image().unwrap(), false))
            .ok()
            .unwrap();
        signal.wait(Some(Instant::now() + Duration::from_secs(5)));
        assert!(w.results.try_recv().is_ok());
        w.stop();
    }
}

#[test]
fn refresh_supersedes_completed_opens_and_fits_before_acknowledgement() {
    for (name, sized) in [
        ("test_assets/single_axis_wide.svg", false),
        ("test_assets/single_axis_wide.png", true),
    ] {
        let mut tree = Tree::default();
        tree.upload(&crate::tree::image_fixture(name)).unwrap();
        let signal = Signal::default();
        let mut assets = Assets::new(
            Loader::new(Settings {
                sources: vec![format!("{}/../../priv", env!("CARGO_MANIFEST_DIR"))],
                decode_at_size: sized,
                ..Default::default()
            })
            .unwrap(),
        );
        let wait = |assets: &Assets| {
            signal.wait(Some(Instant::now() + Duration::from_secs(5)));
            assert!(!assets.worker.as_ref().unwrap().results.is_empty());
        };
        assert!(!assets.drive(&mut tree, &signal).unwrap());
        wait(&assets);
        if sized {
            assert!(assets.drive(&mut tree, &signal).unwrap());
            tree.refresh(180., 170., 1.).unwrap();
            assert!(tree.waiting_for_pixels());
            assert!(!assets.drive(&mut tree, &signal).unwrap());
            wait(&assets);
        }
        // The worker is blocked on the old ticket's acknowledgement. Even
        // preparing the very same fit must not revive that ticket.
        assert_eq!(assets.refresh(&mut tree), sized);
        assert!(tree.needs_images());
        if sized {
            tree.refresh(180., 170., 1.).unwrap();
        }
        assert!(!assets.drive(&mut tree, &signal).unwrap());
        wait(&assets);
        assert!(assets.drive(&mut tree, &signal).unwrap());
        tree.refresh(180., 170., 1.).unwrap();
        if sized {
            assert!(tree.waiting_for_pixels());
            assert!(!assets.drive(&mut tree, &signal).unwrap());
            wait(&assets);
            assert!(assets.drive(&mut tree, &signal).unwrap());
        }
        assert!(!tree.waiting_for_pixels());
        assert!(!tree.needs_images());
    }
}

#[test]
fn a_reply_ready_at_the_indicator_deadline_wins_over_the_loading_wake() {
    for (name, slow) in [
        ("test_assets/single_axis_wide.png", false),
        ("test_assets/single_axis_wide.svg", true),
        ("missing.png", false),
    ] {
        let mut tree = Tree::default();
        tree.upload(&crate::tree::image_fixture(name)).unwrap();
        let loader = Loader::new(Settings {
            sources: vec![format!("{}/../../priv", env!("CARGO_MANIFEST_DIR"))],
            ..Default::default()
        })
        .unwrap();
        let signal = Signal::default();
        let (mut assets, release) = gated(loader, &signal);
        let start = Instant::now();
        assert!(!assets.drive(&mut tree, &signal).unwrap());
        let deadline = start + Duration::from_millis(100);
        assert_eq!(tree.sample_indicators(start), (false, Some(deadline)));
        if slow {
            assert!(!assets.drive(&mut tree, &signal).unwrap());
            assert_eq!(tree.sample_indicators(deadline), (true, None));
        }
        release.send(()).unwrap();
        signal.wait(Some(Instant::now() + Duration::from_secs(5)));
        assert!(assets.drive(&mut tree, &signal).unwrap());
        assert_eq!(tree.sample_indicators(deadline), (false, None));
        assert_eq!(
            tree.sample_indicators(deadline + Duration::from_secs(1)),
            (false, None)
        );
    }
}

#[test]
fn asset_shutdown_cancels_the_acknowledgement_but_joins_the_loader_before_returning() {
    let mut tree = Tree::default();
    tree.upload(&crate::tree::image_fixture(
        "test_assets/single_axis_wide.png",
    ))
    .unwrap();
    let (closing, cancelled) = bounded(1);
    let (release, stalled) = bounded(1);
    let (done, stopped) = bounded(1);
    let limit = Duration::from_secs(5);
    let worker = Worker::start(Signal::default(), move |_, _, publish| {
        assert!(!publish(Source::Failed));
        closing.send(()).unwrap();
        stalled.recv_timeout(limit).unwrap();
    })
    .unwrap();
    worker
        .jobs
        .try_send((tree.next_image().unwrap(), false))
        .ok()
        .unwrap();
    assert!(worker.results.recv_timeout(limit).is_ok());
    std::thread::scope(|scope| {
        scope.spawn(move || {
            worker.stop();
            done.send(()).unwrap();
        });
        cancelled.recv_timeout(limit).unwrap();
        assert!(stopped.is_empty());
        release.send(()).unwrap();
        stopped.recv_timeout(limit).unwrap();
    });
}

#[test]
fn a_runtime_background_worker_wakes_the_idle_tree_once_from_blank_or_loading() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../priv/test_assets")
        .canonicalize()
        .unwrap();
    let scene = |tree: &mut Tree| {
        tree.refresh(48., 24., 1.).unwrap();
        tree.seal().unwrap()
    };
    for (name, expected) in [
        ("single_axis_wide.png", [255, 0, 0, 255]),
        ("missing.png", [254, 242, 242, 255]),
    ] {
        for slow in [false, true] {
            let mut tree = Tree::for_session(0);
            tree.upload(&crate::tree::background_fixture(
                root.join(name).to_str().unwrap(),
            ))
            .unwrap();
            let signal = Signal::default();
            let loader = Loader::new(Settings {
                sources: vec![root.parent().unwrap().display().to_string()],
                runtime_enabled: true,
                allowlist: vec![root.display().to_string()],
                extensions: vec![".png".into()],
                max_file_size: 1 << 20,
                ..Default::default()
            })
            .unwrap();
            let (mut assets, release) = gated(loader, &signal);
            let start = Instant::now();
            assert!(!assets.drive(&mut tree, &signal).unwrap());
            let (false, Some(deadline)) = tree.sample_indicators(start) else {
                panic!("no pending background")
            };
            let blank = scene(&mut tree);
            let pick = |s: &crate::tree::Scene| s.hits.target_at(s.viewport, 2., 10.).unwrap();
            let hit = pick(&blank);
            assert_eq!((hit.1, hit.2, hit.3), (3, 2., 10.));
            let blue = [0, 0, 255, 255].repeat(48 * 24);
            assert_eq!(blank.rasterize().unwrap(), blue);
            let loading = slow.then(|| {
                assert_eq!(tree.sample_indicators(deadline), (true, None));
                let dots = scene(&mut tree);
                assert_eq!(pick(&dots), hit);
                let pixels = dots.rasterize().unwrap();
                assert_ne!(pixels, blue);
                (dots, pixels)
            });
            let until = Instant::now() + Duration::from_secs(5);
            release.send(()).unwrap();
            signal.wait(Some(until));
            assert!(Instant::now() < until, "worker did not wake the actor");
            assert!(assets.drive(&mut tree, &signal).unwrap());
            assert_eq!(tree.sample_indicators(deadline), (false, None));
            let ready = scene(&mut tree);
            assert_eq!(pick(&ready), hit);
            let pixels = ready.rasterize().unwrap();
            assert_eq!(pixels.as_chunks::<4>().0[10 * 48 + 2], expected);
            assert_eq!(blank.rasterize().unwrap(), blue);
            if let Some((dots, old)) = loading {
                assert_ne!(pixels, old);
                assert_eq!(dots.rasterize().unwrap(), old);
            }
            assert!(!assets.drive(&mut tree, &signal).unwrap());
            assert!(!tree.motion_active() && !tree.needs_images());
            assert_eq!(
                tree.sample_indicators(deadline + Duration::from_secs(1)),
                (false, None)
            );
        }
    }
}

fn gated(loader: Loader, signal: &Signal) -> (Assets, Sender<()>) {
    let (release, gate) = bounded(1);
    let mut assets = Assets::new(loader);
    let mut loader = assets.loader.take().unwrap();
    assets.worker = Some(
        Worker::start(signal.clone(), move |req, _, publish| {
            gate.recv_timeout(Duration::from_secs(5)).unwrap();
            loader.fulfill(req, publish);
        })
        .unwrap(),
    );
    (assets, release)
}

#[test]
fn a_missing_svg_becomes_ready_and_renews_a_resident_alias_without_an_edit() {
    let dir = crate::raster_assets::tests::Temp::new("svg-renewal");
    let mut assets = Assets::new(dir.loader());
    let signal = Signal::default();
    let mut tree = Tree::for_session(0);
    let name = "renew.svg";
    tree.upload(&crate::tree::image_fixture(name)).unwrap();
    let frame = |tree: &mut Tree| {
        tree.refresh(80., 100., 1.).unwrap();
        tree.seal().unwrap()
    };
    let open = |tree: &mut Tree, assets: &mut Assets| {
        assert!(!assets.drive(tree, &signal).unwrap());
        signal.wait(Some(Instant::now() + Duration::from_secs(5)));
        assert!(assets.drive(tree, &signal).unwrap());
        assert!(!tree.needs_images());
        frame(tree)
    };
    let rewrite = |height, color| {
        let xml = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="{height}"><rect width="80" height="{height}" fill="{color}"/></svg>"#
        );
        std::fs::write(dir.0.join(name), xml).unwrap();
    };
    let check = |s: &crate::tree::Scene, h: usize, rgba| {
        let data = s.rasterize().unwrap();
        let pixels = data.as_chunks::<4>().0;
        assert_eq!(pixels[80 * 3 + 2], rgba);
        assert_eq!(pixels[80 * h + 2], [0, 0, 255, 255]);
        let (_, id, x, y) = s.hits.target_at(s.viewport, 2., h as f32 + 1.).unwrap();
        assert_eq!((id, x, y), (3, 2., 1.));
        data
    };
    let failed = open(&mut tree, &mut assets);
    let missing = check(&failed, 64, [254, 242, 242, 255]);
    rewrite(80, "red");
    assets.refresh(&mut tree);
    let red = open(&mut tree, &mut assets);
    let first = check(&red, 80, [255, 0, 0, 255]);
    assert!(assets.pictures.named(name).is_some());
    rewrite(40, "lime");
    assets.refresh(&mut tree);
    assert!(frame(&mut tree).rasterize().unwrap() == first);
    let green = open(&mut tree, &mut assets);
    let second = check(&green, 40, [0, 255, 0, 255]);
    assert!(!assets.drive(&mut tree, &signal).unwrap());
    assert!(frame(&mut tree).rasterize().unwrap() == second);
    assert!(check(&red, 80, [255, 0, 0, 255]) == first);
    assert!(check(&failed, 64, [254, 242, 242, 255]) == missing);
}

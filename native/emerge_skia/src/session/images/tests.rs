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

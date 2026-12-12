use super::*;

#[test]
fn closing_a_window_resets_samples_but_keeps_gauges() {
    let mut w = Window::new(Some(Duration::from_millis(10)));
    w.layout = [5, 2, 4];
    w.packed = [6, 12, 3];
    for ms in [4, 1, 7] {
        w.counts
            .timings
            .record(Metric::Present, Duration::from_millis(ms));
    }
    let end = w.start + Duration::from_millis(500);
    for cmd in [StatsCommandNif::Peek, StatsCommandNif::Take] {
        let r = w.close(cmd, end).unwrap();
        let t = r.counts.timings.present_submit;
        assert_eq!((t.count, t.min_ms, t.avg_ms, t.max_ms), (3, 1., 4., 7.));
        assert_eq!(r.frames().fps, 6.);
    }
    let idle = w.close(StatsCommandNif::Take, end + PERIOD).unwrap();
    assert_eq!(idle.frames().frame_count, 0);
    assert_eq!(idle.frames().display_fps, 100.);
    assert_eq!((idle.layout, idle.packed), ([5, 2, 4], [6, 12, 3]));
    assert!(Display::next_report(false).is_none());
}

#[test]
fn a_slow_report_requires_logs_and_is_limited_per_stage_per_session() {
    let quiet = Collector::new(true, false, None);
    assert!(!quiet.log_slow(0, SLOW));
    let stats = Collector::new(false, true, None);
    assert!(!stats.log_slow(0, Duration::ZERO));
    assert!(stats.log_slow(0, SLOW));
    assert!(!stats.log_slow(0, SLOW));
    assert!(stats.log_slow(1, SLOW));
}

#[test]
fn full_reader_is_a_subset_of_refusals_not_a_native_lease_release() {
    let stats = Collector::new(true, false, None);
    stats.video(true, Err(&video::Refusal::Busy), None);
    stats.video(
        true,
        Err(&video::Refusal::Failed("reader stopped".into())),
        None,
    );
    let counts = stats.reading(StatsCommandNif::Take).unwrap().counts;
    assert_eq!(
        (
            counts.media.dmabuf_submitted,
            counts.media.rejected,
            counts.reader_busy
        ),
        (2, 2, 1)
    );
    assert_eq!(
        (
            counts.media.leases_released,
            counts.media.published,
            counts.media.dmabuf_snapshot.count
        ),
        (0, 0, 0)
    );
    assert_eq!(
        stats
            .reading(StatsCommandNif::Peek)
            .unwrap()
            .counts
            .reader_busy,
        0
    );
}

#[cfg(all(
    target_os = "linux",
    any(
        all(feature = "wayland", feature = "vulkan"),
        all(feature = "opengl", any(feature = "wayland", feature = "drm"))
    )
))]
#[test]
fn direct_import_and_eventual_lease_retirement_can_land_in_different_windows() {
    let s = Collector::new(true, false, None);
    s.video(
        true,
        Ok(&video::Outcome::Direct),
        Some(Duration::from_micros(80)),
    );
    let v = s.reading(StatsCommandNif::Take).unwrap().counts.media;
    assert_eq!(
        (
            v.direct_gpu_imports,
            v.direct_gpu_import.count,
            v.published,
            v.dmabuf_snapshot.count,
            v.leases_released
        ),
        (1, 1, 1, 0, 0)
    );
    s.gpu_retired(true, true);
    s.gpu_video_draws(3, 2);
    let v = s.reading(StatsCommandNif::Peek).unwrap().counts.media;
    assert_eq!(
        (
            v.dmabuf_submitted,
            v.leases_released,
            v.gpu_retention_copies,
            v.direct_gpu_draws,
            v.retained_gpu_draws
        ),
        (0, 1, 1, 3, 2)
    );
}

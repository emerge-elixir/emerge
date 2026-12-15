use super::*;

fn rows(n: usize, gap: f32) -> Vec<Member> {
    let mut keys = SlotMap::with_key();
    let mut actions = Actions::default();
    actions.set(40, true);
    (0..n)
        .scan(0.25, |y, i| {
            let height = [32., 48.][i % 2];
            let row = Member {
                key: Attachment(keys.insert(()), i as u64 + 7),
                base: [3., *y],
                site: PlainListener {
                    size: [80., height],
                    id: (n - i) as u64 * 3,
                    scale: 1.5,
                    actions,
                },
            };
            *y += height + gap;
            Some(row)
        })
        .collect()
}

fn window(bank: &MemberPages, rows: &[Member], shift: f32) -> Window {
    let (pages, ordered) = bank.freeze_rows(rows.len(), rows.iter().copied(), shift);
    Window {
        clip: Rect {
            x: -10.,
            y: -1024.,
            width: 120.,
            height: 1_000_000.,
        },
        shift: [0., shift],
        members: Some(pages),
        ordered_members: ordered,
        ..Window::default()
    }
}

#[test]
fn page_seeks_match_reverse_scan_at_edges_gaps_and_mask_changes() {
    let mut bank = MemberPages::default();
    bank.reserve(1, 20_000, 1, Budget(0)).unwrap();
    for n in [1, 6, 31, 32, 33, 63, 64, 65, 128, 512, 20_000] {
        for gap in [0., 4.] {
            let mut rows = rows(n, gap);
            // A front row may miss by width or mask on a shared edge.
            for row in rows.iter_mut().skip(32).step_by(32) {
                row.site.size[0] = 15.;
                row.site.actions.set(40, false);
                row.site.actions.set(42, true);
            }
            let w = window(&bank, &rows, -7.125);
            assert_eq!(w.ordered_members.vertical, n > MEMBER_LEAF);
            let pages = w.members.as_ref().unwrap();
            for i in [0, 1, 31, 32, 63, 64, n / 2, n - 1]
                .into_iter()
                .filter(|&i| i < n)
            {
                let top = rows[i].base[1] + w.shift[1];
                let bottom = top + rows[i].site.size[1];
                for y in [
                    top.next_down(),
                    top,
                    top.next_up(),
                    bottom,
                    bottom.next_up(),
                ] {
                    for (x, mask) in [
                        (7., Actions::CLICK),
                        (50., u32::MAX),
                        (84., u32::MAX),
                        (8., Actions::MOUSE_UP),
                    ] {
                        let query = HitQuery::Point(mask);
                        let test = |row: &Member| row.hit(x, y, w.clip, query, w.shift);
                        let expected = pages.rfind(test);
                        assert_eq!(w.hit(x, y, query, [0.; 2]), expected);
                        let (mut comparisons, mut probes) = (0, 0);
                        let got = pages.seek_pair(
                            Member::split,
                            |v| {
                                comparisons += 1;
                                v.top + w.shift[1] <= y
                            },
                            |row| {
                                probes += 1;
                                test(row)
                            },
                        );
                        assert_eq!(got, expected, "n={n} row={i} x={x} y={y}");
                        assert!(probes <= 2 && comparisons <= n.next_power_of_two().ilog2() + 2);
                    }
                }
            }
        }
    }
}

#[test]
fn unordered_and_precision_collapsed_rows_scan_and_old_readers_keep_their_proof() {
    let mut bank = MemberPages::default();
    bank.reserve(1, 128, 5, Budget(0)).unwrap();
    let mut rows = rows(128, 0.);
    let pin = window(&bank, &rows, 0.);
    assert!(pin.ordered_members.vertical);
    let key = rows[0].key;
    assert!(!window(&bank, &rows, 1e20).ordered_members.vertical);
    rows[32].base[1] -= 1.;
    assert!(!window(&bank, &rows, 0.).ordered_members.vertical);
    rows[32].base[1] += 1.;
    rows.reverse();
    let reversed = window(&bank, &rows, 0.);
    assert!(!reversed.ordered_members.vertical);
    #[cfg(target_pointer_width = "64")]
    {
        assert!(pin.ordered_members.keys);
        assert!(!reversed.ordered_members.keys);
    }
    for row in &rows {
        let query = HitQuery::Capture(row.key);
        let hit = pin.hit(-10., 600., query, [0.; 2]);
        assert_eq!(hit, reversed.hit(-10., 600., query, [0.; 2]));
        assert_eq!(hit.unwrap().0.id, row.site.id);
    }
    let query = HitQuery::Capture(key);
    assert_eq!(pin.hit(900., -400., query, [0.; 2]).unwrap().0.key, key);
    assert!(
        pin.hit(
            0.,
            0.,
            HitQuery::Capture(Attachment(key.0, key.1 + 1)),
            [0.; 2]
        )
        .is_none()
    );
    // A translated outer program can collapse every start to the same y.
    let outer = [0., 1e20];
    assert_eq!(
        pin.hit(4., outer[1], HitQuery::Point(Actions::CLICK), outer)
            .unwrap()
            .0
            .id,
        3
    );
    assert_eq!(
        pin.hit(4., 1., HitQuery::Point(Actions::CLICK), [0.; 2])
            .unwrap()
            .0
            .key,
        key
    );
}

#[test]
fn three_rounded_edges_and_repeated_capture_keys_keep_reverse_priority() {
    let mut bank = MemberPages::default();
    bank.reserve(1, 65, 1, Budget(0)).unwrap();
    let mut repeated = rows(65, 0.);
    let mut rows = repeated.clone();
    // Distinct starts, strictly positive heights, no pairwise overlap, but
    // both succeeding starts subtract to exactly the first row's height.
    rows[0].base[1] = -256.;
    rows[0].site.size[1] = 256.;
    rows[1].base[1] = 0.;
    rows[1].site.size[1] = f32::EPSILON;
    rows[2].base[1] = f32::EPSILON;
    rows[1].site.size[0] = 10.;
    rows[2].site.size[0] = 10.;
    let w = window(&bank, &rows, 0.);
    assert!(!w.ordered_members.vertical);
    let query = HitQuery::Point(Actions::CLICK);
    assert_eq!(
        w.hit(40., f32::EPSILON, query, [0.; 2]).unwrap().0.id,
        rows[0].site.id
    );

    drop(w); // one reader reserved
    repeated[32].key = repeated[31].key;
    let w = window(&bank, &repeated, 0.);
    assert!(w.ordered_members.vertical);
    #[cfg(target_pointer_width = "64")]
    assert!(!w.ordered_members.keys);
    let query = HitQuery::Capture(repeated[31].key);
    assert_eq!(
        w.hit(-1., -1., query, [0.; 2]).unwrap().0.id,
        repeated[32].site.id
    );
}

#[test]
fn member_forks_fit_the_existing_ordinal_reservation() {
    // Sharing just Actions leaves the same aligned stride on x86-64.
    #[cfg(target_arch = "x86_64")]
    assert_eq!(
        size_of::<Member>(),
        size_of::<(Attachment, [f32; 2], [f32; 2], u64, f32)>()
    );
    for n in [0, 6, 32, 33, 512, 20_000] {
        for readers in [1, 5] {
            for b in [Budget(0), Budget(80)] {
                assert!(
                    member_credits(n, readers, b)
                        <= Pages::<Member, 32>::charge(1, n as u128, readers as u128 + 4, b)
                );
            }
        }
    }
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[test]
fn large_packed_window_does_not_allocate_on_seal_or_lookup() {
    crate::tree::tests::heap_test(|c| {
        let rows = rows(512, 0.);
        let mut bank = MemberPages::default();
        bank.reserve(1, rows.len(), 5, Budget(0)).unwrap();
        c.zero("pack, pin, seek and release", || {
            let pins = std::array::from_fn::<_, 5, _>(|i| window(&bank, &rows, -(i as f32)));
            for w in &pins {
                let hit = w
                    .hit(10., 4., HitQuery::Point(Actions::CLICK), [0.; 2])
                    .unwrap();
                assert_eq!(hit.0.key, rows[0].key);
            }
        });
    });
}

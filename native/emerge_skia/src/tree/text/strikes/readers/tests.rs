use super::*;

fn prepare(t: &mut Arc<Strikes>, key: StrikeKey, labels: &[Option<&str>]) -> Pending {
    let mut pending = Pending::default();
    let mut reads = labels
        .iter()
        .enumerate()
        .map(|(i, s)| Read(key, s.map_or(ReadSource::Full, |_| ReadSource::Wire(i))))
        .collect::<Vec<_>>();
    let deltas = if t.entries.contains_key(&key) {
        &[][..]
    } else {
        &[(None, Some(key))][..]
    };
    Strikes::admit_readers(
        t,
        &mut reads,
        |r| {
            if let ReadSource::Wire(i) = r {
                labels[i]
            } else {
                None
            }
        },
        deltas,
        false,
        &mut Vec::new(),
        &mut pending,
    )
    .unwrap();
    if !deltas.is_empty() {
        Arc::make_mut(t).commit(deltas);
    }
    pending
}

#[test]
fn exact_values_and_only_new_ids_across_pinned_and_abandoned_edits() {
    for (face, size) in [
        (Face::default(), 17.5),
        (
            Face {
                family: Family::Mono,
                weight: Weight::SemiBold,
                italic: true,
            },
            321.25,
        ),
    ] {
        let key = StrikeKey::new(face, size);
        let mut t = Arc::new(Strikes::default());
        let cmap = face.cmap();
        let id = |c| cmap.map(c).map_or(0, |g| g.to_u32() as u16);
        let take = crate::tree::text::take_queries;
        take();
        prepare(&mut t, key, &[Some("A"), Some("κ κ")]).publish(&t);
        let first = t.get(key).clone();
        let bank = first.sparse.as_ref().unwrap();
        assert_eq!(take().0, 1);
        assert!(bank.contains(id('κ')) && !bank.contains(id('λ')));
        drop(prepare(&mut t, key, &[Some("λ λ"), Some("λκ")]));
        assert_eq!(take(), (1, 1));
        assert!(!bank.contains(id('λ')));
        let extension = prepare(&mut t, key, &[Some("Aλκ\u{10ffff}"), Some("λ")]);
        assert_eq!(take(), (1, 1));
        assert!(!bank.contains(id('λ')));
        extension.publish(&t);
        prepare(&mut t, key, &[Some("λ \u{10ffff}")]).publish(&t);
        assert_eq!(take(), (0, 0));
        assert!(Arc::ptr_eq(&first, t.get(key)));
        // An arbitrary-input consumer sharing the key promotes it. The sealed
        // generation, including its values, stays alive independently.
        prepare(&mut t, key, &[Some("A"), None]).publish(&t);
        assert!(t.dense(key));
        for id in (0..bank.count())
            .map(|i| i as u16)
            .filter(|&id| bank.contains(id))
        {
            let (w, b) = first.metric(id);
            let (full, ink) = t.get(key).metric(id);
            assert_eq!(w.to_bits(), full.to_bits());
            assert_eq!(b, ink);
        }
    }
}

#[test]
fn larger_extensions_copy_the_compact_bank_then_promote_at_capacity() {
    let key = StrikeKey::new(Face::default(), 14.);
    let mut t = Arc::new(Strikes::default());
    prepare(&mut t, key, &[Some("A")]).publish(&t);
    let pin = t.get(key).clone();
    let many: String = ('Α'..='Ω').collect();
    prepare(&mut t, key, &[Some(&many)]).publish(&t);
    assert!(!Arc::ptr_eq(&pin, t.get(key)));
    let alpha = Face::default().cmap().map('Α').unwrap().to_u32() as u16;
    assert!(!pin.sparse.as_ref().unwrap().contains(alpha));
    assert!(t.get(key).sparse.as_ref().unwrap().contains(alpha));
    let large: String = ('\u{0040}'..='\u{052f}').collect();
    prepare(&mut t, key, &[Some(&large)]).publish(&t);
    assert!(t.dense(key));
}

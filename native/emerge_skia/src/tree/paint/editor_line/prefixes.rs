use super::*;

// Give every scalar a distinct stop, even combining marks. These are unit
// advances, not assumptions about a particular installed font's glyphs.
fn check(chars: &[char], width: f32, gaps: [f32; 2]) {
    let glyphs = chars
        .iter()
        .map(|&c| {
            let mut g = text::Glyph::default();
            g.line_break = text::Break::of(c);
            g
        })
        .collect::<Vec<_>>();
    let spacing = text::Spacing(gaps);
    let src = multiline::Source {
        glyphs: &glyphs,
        widths: &[1.],
        scale: 1.,
        spacing,
        height: 1.,
    };
    let mut stops = multiline::Stops {
        spacing,
        ..Default::default()
    };
    let measure = |s: &[char]| {
        s.len() as f32
            + s.windows(2)
                .map(|p| gaps[0] + if p[0] == ' ' { gaps[1] } else { 0. })
                .sum::<f32>()
    };
    let mut start = 0;
    for row in src.rows(width) {
        let r = row.range();
        assert_eq!(r.start, start);
        let line = &chars[r.clone()];
        assert!(!line.contains(&'\n'));
        assert_eq!(row.width, measure(line));
        assert!(row.width <= width);
        for (i, x) in src.stops(row).enumerate() {
            assert_eq!(x, measure(&line[..i]));
        }
        start = r.end + usize::from(chars.get(r.end) == Some(&'\n'));
        stops.row(row, src.stops(row));
    }
    let rows = &stops.rows;
    assert_eq!(rows.last().unwrap().end as usize, chars.len());
    if chars.iter().copied().eq("a abc de".chars()) && width == 4. {
        assert_eq!(
            rows.iter()
                .map(|r| (r.start, r.end, r.width))
                .collect::<Vec<_>>(),
            [(0, 2, 2.), (2, 6, 4.), (6, 8, 2.)]
        );
    }
    let key = Attachment(Key::default(), 0);
    let table = Lines(HashMap::from([(
        key,
        Entry {
            marked: None,
            value_revision: 0,
            pens: Arc::new(Pens {
                strike: None,
                stops,
            }),
            basis: multiline::Basis {
                revision: 0,
                left: 2.,
                top: 3.,
                width,
                scale: 1.,
                align: Alignment::Start,
            },
            height: 1.,
        },
    )]));
    let rows = &table.0[&key].pens.stops.rows;
    for cursor in 0..=chars.len() {
        let i = multiline::row_index(rows, cursor);
        let row = rows[i];
        assert!(cursor <= row.end as usize);
        let x = measure(&chars[row.start as usize..cursor]);
        assert_eq!(src.edge(row, cursor), x);
        let pick = table.pick(key, [2. + f64::from(x), 3.5 + i as f64], false, false);
        assert!(matches!(pick,Some(editor::Pick::Caret(c,false)) if c==cursor));
    }
}

#[test]
fn every_edited_scalar_prefix_wraps_and_picks_from_its_own_line_start() {
    for text in [
        "a abc de",
        "a  abc de",
        "a abc\nde\n",
        "é é中🙂 de",
        "a e\u{301}c de",
        "\n\n",
    ] {
        let chars = text.chars().collect::<Vec<_>>();
        for n in 0..=chars.len() {
            for (width, gaps) in [
                (3.5, [0.; 2]),
                (4., [0.; 2]),
                (4.5, [0.; 2]),
                (5., [0.25, 0.5]),
            ] {
                check(&chars[..n], width, gaps);
            }
        }
    }
}

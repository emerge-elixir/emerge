//! CPU visibility gate for the actual Borders showcase, not a timing test.
use super::*;
use crate::tree::tests::scrolling::set_input;

const PORT: u64 = 33;
const CARDS: [u64; 3] = [236, 242, 248];
const RECIPE: u64 = 255;
const W: usize = 960;
const H: usize = 900;

fn bounds(t: &Tree, id: u64) -> Rect {
    t.layers.frames[t.elements.ids[&id]]
}
fn select(t: &mut Tree, serial: u64) -> f32 {
    let port = bounds(t, PORT);
    let card = bounds(t, CARDS[0]);
    let offset = (card.y + card.height / 2. - port.y - port.height / 2.).round();
    let range = t.layers.scroll.view(t.elements.ids[&PORT]).range[1];
    assert!((0.0..range).contains(&offset));
    assert!(set_input(
        t,
        PORT,
        [0., f64::from(offset) / f64::from(range)],
        serial,
        None
    ));
    t.refresh(W as f32, H as f32, 1.).unwrap();
    assert_eq!(
        t.layers.scroll.view(t.elements.ids[&PORT]).offset()[1],
        offset
    );
    offset
}

#[derive(Debug, PartialEq)]
struct Regions([Rect; 4]);
impl Regions {
    fn new(t: &Tree, offset: f32) -> Self {
        let port = bounds(t, PORT);
        Self([CARDS[0], CARDS[1], CARDS[2], RECIPE].map(|id| {
            let mut r = bounds(t, id);
            r.y -= offset;
            assert!(r.x >= port.x && r.x + r.width <= port.x + port.width);
            assert!(r.y >= port.y && r.y + r.height <= port.y + port.height);
            if id == RECIPE {
                r.x += 16.;
                r.y += 16.;
                r.width -= 32.;
                r.height -= 32.;
            } else {
                // Include the shadow above and below the opaque card, but
                // exclude side fringes where the adjacent orbit also paints.
                r.x += 32.;
                r.width -= 64.;
                r.y -= 32.;
                r.height += 64.;
            }
            assert!(
                r.width > 0.
                    && r.height > 0.
                    && r.x >= port.x
                    && r.x + r.width <= port.x + port.width
                    && r.y >= port.y
                    && r.y + r.height <= port.y + port.height,
                "{r:?} outside {port:?}"
            );
            r
        }))
    }
    fn sample(&self, t: &mut Tree, at: Instant) -> [Bytes; 4] {
        t.sample_motion(at);
        t.refresh(W as f32, H as f32, 1.).unwrap();
        let pixels = t.seal().unwrap().rasterize().unwrap();
        self.0.map(|r| {
            let x = r.x.floor() as usize..(r.x + r.width).ceil() as usize;
            (r.y.floor() as usize..(r.y + r.height).ceil() as usize)
                .flat_map(|y| &pixels[(W * y + x.start) * 4..(W * y + x.end) * 4])
                .copied()
                .collect()
        })
    }
}

#[derive(Debug, PartialEq)]
enum Failure {
    Frozen(u64),
    ChangedRecipe,
    BlankRecipe,
}
fn coverage(start: &[Bytes; 4], later: &[Bytes; 4]) -> Result<(), Failure> {
    for (i, id) in CARDS.into_iter().enumerate() {
        if start[i] == later[i] {
            return Err(Failure::Frozen(id));
        }
    }
    if start[3] != later[3] {
        return Err(Failure::ChangedRecipe);
    }
    if !start[3].as_chunks::<4>().0.windows(2).any(|p| p[0] != p[1]) {
        return Err(Failure::BlankRecipe);
    }
    Ok(())
}

#[test]
fn every_shadow_orbit_moves_beside_a_stationary_painted_recipe() {
    let wire = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../bench/external_fixtures/emerge_demo_showcase_borders/full.emrg"
    ))
    .unwrap();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
    present_initial(&mut t, start, W as f32, H as f32, 1.);
    let offset = select(&mut t, 1);
    let regions = Regions::new(&t, offset);
    let first = regions.sample(&mut t, start);
    let later = regions.sample(&mut t, at(112));
    assert_eq!(coverage(&first, &later), Ok(()));
    assert_eq!(coverage(&first, &first), Err(Failure::Frozen(CARDS[0])));
    // At each card's own loop boundary the other two still move. A probe
    // contaminated by a neighbor's shadow would miss the frozen region.
    for (period, id) in [(2400, 242), (2800, 236), (3400, 248)] {
        let reset = regions.sample(&mut t, at(period));
        for (i, card) in CARDS.into_iter().enumerate() {
            assert_eq!(first[i] == reset[i], card == id);
        }
        assert_eq!(coverage(&first, &reset), Err(Failure::Frozen(id)));
    }
    let height = bounds(&t, 35).height;
    p.apply(
        &set(35, 3, block(&[vec![1, 0], px(2, f64::from(height) + 400.)])),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at(3400));
    t.refresh(W as f32, H as f32, 1.).unwrap();
    let moved = select(&mut t, 2);
    assert_eq!(moved, offset + 400.);
    assert_eq!(Regions::new(&t, moved), regions);
    let shifted = regions.sample(&mut t, at(3512));
    assert_eq!(coverage(&first, &shifted), Ok(()));

    p.apply(&set(260, 5, text("Changed")), 1.)
        .unwrap()
        .install_at(&mut t, at(3600));
    let changed = regions.sample(&mut t, at(3700));
    assert_eq!(coverage(&shifted, &changed), Err(Failure::ChangedRecipe));
    let mut blank = shifted;
    blank[3].fill(0);
    let mut other = changed;
    other[3].fill(0);
    assert_eq!(coverage(&blank, &other), Err(Failure::BlankRecipe));

    assert!(set_input(&mut t, PORT, [0., 0.], 3, None));
    let top = regions.sample(&mut t, at(3800));
    let still = regions.sample(&mut t, at(4000));
    assert_eq!(coverage(&top, &still), Err(Failure::Frozen(CARDS[0])));
}

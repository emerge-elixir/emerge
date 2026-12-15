//! Provision immutable, typed arrays by aggregate element counts, not by
//! guessing the eventual length of a wrapped line. Readers take no locks.
//! Publishing or replacing a reference never copies a neighbour's payload.
use super::{Budget, pool};
use std::{
    fmt,
    ops::{Index, IndexMut, Range},
};

#[cfg(test)]
pub(super) mod meter {
    use super::super::{Command, Hit, Scope};
    use skia_safe::Point;
    use std::{any::TypeId, cell::Cell};
    thread_local! { pub static BYTES:Cell<[usize;3]>=const{Cell::new([0;3])}; }
    pub fn write<T: 'static>(len: usize) {
        let t = TypeId::of::<T>();
        let index = if t == TypeId::of::<(Scope, Command)>() {
            0
        } else if t == TypeId::of::<Point>() || t == TypeId::of::<u16>() {
            1
        } else if t == TypeId::of::<Hit>() {
            2
        } else {
            return;
        };
        let mut bytes = BYTES.get();
        bytes[index] += len * size_of::<T>();
        BYTES.set(bytes);
    }
}
fn stock_count(n: u128, b: Budget) -> u128 {
    n + (n * b.0 as u128).div_ceil(100)
}
mod arena;
pub(super) use arena::{Arena, Chunk, Ref, Stock};
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simultaneous_final_readers_return_every_reserved_slot() {
        let mut stock = Stock::default();
        stock.reserve(4).unwrap();
        for _ in 0..32 {
            let a = std::array::from_fn::<_, 4, _>(|i| stock.put(i));
            let b = a.clone();
            let start = std::sync::Barrier::new(2);
            let barrier = &start;
            std::thread::scope(|s| {
                s.spawn(move || {
                    barrier.wait();
                    drop(a);
                });
                barrier.wait();
                drop(b);
            });
        }
    }
}
#[derive(Clone)]
enum Slice<T, S> {
    Empty,
    Leaf(Chunk<T>),
    Fork(Ref<Fork<T, S>>),
}
// Ordinary arrays split by ordinal. A search-only bank can use the same
// slot for the first key on the right, without a second index allocation.
struct Fork<T, S> {
    split: S,
    sides: [Slice<T, S>; 2],
}
impl<T, S> Slice<T, S> {
    fn rfind<R>(&self, f: &mut impl FnMut(&T) -> Option<R>) -> Option<R> {
        match self {
            Self::Empty => None,
            Self::Leaf(v) => v.iter().rev().find_map(f),
            Self::Fork(p) => p.sides[1].rfind(f).or_else(|| p.sides[0].rfind(f)),
        }
    }
    fn edge(&self, right: bool) -> &T {
        match self {
            Self::Empty => unreachable!("empty child of page fork"),
            Self::Leaf(v) => &v[if right { v.len() - 1 } else { 0 }],
            Self::Fork(p) => p.sides[usize::from(right)].edge(right),
        }
    }
}
impl<T> Slice<T, usize> {
    fn chunk(&self, i: usize) -> &[T] {
        match self {
            Self::Empty => &[],
            Self::Leaf(v) => &v[i..],
            Self::Fork(n) => {
                if i < n.split {
                    n.sides[0].chunk(i)
                } else {
                    n.sides[1].chunk(i - n.split)
                }
            }
        }
    }
}
// The first leaf costs at least one item, each further leaf costs N more.
// A binary tree with k leaves has k-1 forks. Price the exact same
// slots we provision, including headroom, before narrowing to address space.
#[derive(Clone, Copy)]
struct PagePlan {
    width: usize,
    leaves: u128,
    forks: u128,
}
impl PagePlan {
    fn new(width: usize, records: u128, items: u128, versions: u128, b: Budget) -> Self {
        let count = |n| stock_count(versions * n, b);
        let r = records.min(items);
        let n = width as u128;
        // With k nonempty records the maximum leaf count is k + (items-k)/n,
        // maximized at k=r. Fork count alone is maximized at k=1. These
        // maxima need not occur in the same partition or pinned generation.
        Self {
            width,
            leaves: count(if r == 0 { 0 } else { r + (items - r) / n }),
            forks: count(if r == 0 { 0 } else { (items - 1) / n }),
        }
    }
    fn charge<T, S>(self) -> u128 {
        Arena::<T>::page_charge(self.leaves, self.width as u128, Budget(0))
            + Stock::<Fork<T, S>>::charge(self.forks, Budget(0))
    }
}

pub(super) trait Width: Copy + Default {
    fn items(self) -> usize;
}
#[derive(Clone, Copy, Default)]
pub(super) struct Fixed<const N: usize>;
impl<const N: usize> Width for Fixed<N> {
    fn items(self) -> usize {
        N
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum GlyphWidth {
    #[default]
    Compact,
    Wide,
}
impl Width for GlyphWidth {
    fn items(self) -> usize {
        match self {
            Self::Compact => 32,
            Self::Wide => 128,
        }
    }
}
impl GlyphWidth {
    pub fn choose<T>(records: usize, items: usize, versions: usize) -> Self {
        let plan = |w: Self| {
            PagePlan::new(
                w.items(),
                records as u128,
                items as u128,
                versions as u128,
                Budget(0),
            )
        };
        let (small, big) = (plan(Self::Compact), plan(Self::Wide));
        if big.forks < small.forks && big.charge::<T, usize>() <= small.charge::<T, usize>() {
            Self::Wide
        } else {
            Self::Compact
        }
    }
    pub fn charge<T>(self, records: u128, items: u128, versions: u128, b: Budget) -> u128 {
        PagePlan::new(self.items(), records, items, versions, b).charge::<T, usize>()
    }
}
pub(super) type Pages<T, const N: usize, S = usize> = Bank<T, Fixed<N>, S>;
pub(super) type GlyphBank<T> = Bank<T, GlyphWidth>;
pub(super) struct Bank<T, W, S = usize> {
    width: W,
    leaves: Arena<T>,
    branches: Stock<Fork<T, S>>,
}
impl<T, W, S> Bank<T, W, S> {
    pub fn new(width: W) -> Self {
        Self {
            width,
            leaves: Arena::default(),
            branches: Stock::default(),
        }
    }
}
impl<T, W: Default, S> Default for Bank<T, W, S> {
    fn default() -> Self {
        Self::new(W::default())
    }
}
impl<T, const N: usize, S> Pages<T, N, S> {
    pub fn charge(records: u128, items: u128, versions: u128, b: Budget) -> u128 {
        PagePlan::new(N, records, items, versions, b).charge::<T, S>()
    }
}
impl<T: Clone + 'static, W: Width, S> Bank<T, W, S> {
    pub fn width(&self) -> W {
        self.width
    }
    #[cfg(test)]
    pub fn usage(&self) -> [(usize, usize); 2] {
        [self.leaves.usage(), self.branches.usage()]
    }
    #[cfg(test)]
    pub fn high_water(&self) -> [usize; 2] {
        [self.leaves.high_water(), self.branches.high_water()]
    }
    #[cfg(any(test, feature = "bench-diagnostics"))]
    pub fn payload_floor(&self) -> usize {
        // Every issued or idle slot has inline payload space.
        self.leaves.backing_floor() + self.branches.backing_floor()
    }
    // Only unissued payload space, excluding headers and internal forks.
    #[cfg(test)]
    pub fn free_leaf_payload_bytes(&self) -> usize {
        self.leaves.free_payload()
    }
    pub fn reserve(
        &mut self,
        records: usize,
        items: usize,
        versions: usize,
        b: Budget,
    ) -> Result<(), String> {
        let plan = PagePlan::new(
            self.width.items(),
            records as u128,
            items as u128,
            versions as u128,
            b,
        );
        let leaves = usize::try_from(plan.leaves).map_err(pool::capacity_error)?;
        let forks = usize::try_from(plan.forks).map_err(pool::capacity_error)?;
        self.leaves.reserve(leaves, plan.width)?;
        self.branches.reserve(forks)
    }
    fn build(
        &self,
        n: usize,
        fill: &mut impl FnMut(&mut arena::Writer<'_, T>, usize),
        separator: &impl Fn(usize, &Slice<T, S>) -> S,
    ) -> Slice<T, S> {
        if n == 0 {
            return Slice::Empty;
        }
        let width = self.width.items();
        if n <= width {
            return Slice::Leaf(self.leaves.fill(|b| {
                #[cfg(test)]
                meter::write::<T>(n);
                fill(b, n)
            }));
        }
        let split = (n.div_ceil(width) / 2) * width;
        let left = self.build(split, fill, separator);
        let right = self.build(n - split, fill, separator);
        Slice::Fork(self.branches.put(Fork {
            split: separator(split, &right),
            sides: [left, right],
        }))
    }
    // Stream selected members directly into their sealed pages.
    fn save_iter_with(
        &self,
        len: usize,
        mut values: impl Iterator<Item = T>,
        separator: impl Fn(usize, &Slice<T, S>) -> S,
    ) -> Frozen<T, S> {
        let data = self.build(
            len,
            &mut |b, n| {
                b.extend(values.by_ref().take(n));
                debug_assert_eq!(b.len(), n);
            },
            &separator,
        );
        debug_assert!(values.next().is_none());
        Frozen { len, data }
    }
    pub fn save_by(
        &self,
        len: usize,
        values: impl Iterator<Item = T>,
        key: impl Fn(&T) -> S,
    ) -> Frozen<T, S> {
        self.save_iter_with(len, values, |_, right| key(right.edge(false)))
    }
}
impl<T: Clone + 'static, W: Width> Bank<T, W> {
    #[cfg(test)]
    fn save_iter(&self, len: usize, values: impl Iterator<Item = T>) -> Frozen<T> {
        self.save_iter_with(len, values, |split, _| split)
    }
    pub fn save(&self, mut v: &[T]) -> Frozen<T> {
        Frozen {
            len: v.len(),
            data: self.build(
                v.len(),
                &mut |b, n| {
                    b.extend(v[..n].iter().cloned());
                    v = &v[n..]
                },
                &|split, _| split,
            ),
        }
    }
    pub fn freeze(&self, b: &Buffer<T>) -> Buffer<T> {
        Buffer::Frozen(self.save(b.vec()))
    }
}
#[derive(Clone)]
pub(super) struct Frozen<T, S = usize> {
    len: usize,
    data: Slice<T, S>,
}
impl<T, S: Copy> Frozen<T, S> {
    pub fn rfind<R>(&self, mut f: impl FnMut(&T) -> Option<R>) -> Option<R> {
        self.data.rfind(&mut f)
    }
    // Last start <= sample, then its predecessor (possibly on the previous
    // page). The caller proves that no earlier interval can contain it.
    #[inline]
    pub fn seek_pair<R>(
        &self,
        key: impl Fn(&T) -> S,
        mut before: impl FnMut(S) -> bool,
        mut test: impl FnMut(&T) -> Option<R>,
    ) -> Option<R> {
        let mut node = &self.data;
        let mut previous = None;
        while let Slice::Fork(p) = node {
            let right = before(p.split);
            if right {
                previous = Some(&p.sides[0]);
            }
            node = &p.sides[usize::from(right)];
        }
        let Slice::Leaf(rows) = node else { return None };
        // Preserve the cheap front hit when the pointer is over the last row.
        let end = if before(key(rows.last()?)) {
            rows.len()
        } else {
            rows.partition_point(|v| before(key(v)))
        };
        let (last, earlier) = rows[..end].split_last()?;
        test(last).or_else(|| {
            let prior = earlier.last().or_else(|| previous.map(|p| p.edge(true)))?;
            test(prior)
        })
    }
}
impl<T> Frozen<T> {
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn at(&self, i: usize) -> &T {
        &self.data.chunk(i)[0]
    }
}
pub(super) enum Buffer<T> {
    Build(Vec<T>),
    Frozen(Frozen<T>),
}
impl<T> Default for Buffer<T> {
    fn default() -> Self {
        Self::Build(Vec::new())
    }
}
impl<T> Buffer<T> {
    pub fn vec(&self) -> &Vec<T> {
        match self {
            Self::Build(v) => v,
            _ => unreachable!("builder"),
        }
    }
    pub fn edit(&mut self) -> &mut Vec<T> {
        match self {
            Self::Build(v) => v,
            _ => unreachable!("immutable recording"),
        }
    }
    pub fn len(&self) -> usize {
        match self {
            Self::Build(v) => v.len(),
            Self::Frozen(v) => v.len,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn capacity(&self) -> usize {
        self.vec().capacity()
    }
    pub fn push(&mut self, v: T)
    where
        T: 'static,
    {
        #[cfg(test)]
        meter::write::<T>(1);
        self.edit().push(v)
    }
    pub fn clear(&mut self) {
        self.edit().clear()
    }
    pub fn chunk(&self, r: Range<usize>) -> &[T] {
        if r.is_empty() {
            return &[];
        }
        match self {
            Self::Build(v) => &v[r],
            Self::Frozen(v) => {
                let s = v.data.chunk(r.start);
                &s[..s.len().min(r.len())]
            }
        }
    }
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &T> {
        (0..self.len()).map(|i| &self[i])
    }
}
impl<T> Index<usize> for Buffer<T> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        match self {
            Self::Build(v) => &v[i],
            Self::Frozen(v) => &v.data.chunk(i)[0],
        }
    }
}
impl<T> IndexMut<usize> for Buffer<T> {
    fn index_mut(&mut self, i: usize) -> &mut T {
        &mut self.edit()[i]
    }
}
impl<T: PartialEq> PartialEq for Buffer<T> {
    fn eq(&self, b: &Self) -> bool {
        match (self, b) {
            (Self::Build(l), Self::Build(r)) => l == r,
            _ => self.len() == b.len() && self.iter().eq(b.iter()),
        }
    }
}
impl<T: fmt::Debug> fmt::Debug for Buffer<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

#[cfg(test)]
mod glyph_tests {
    use super::*;

    #[test]
    fn partition_bounds_match_actual_pages_for_every_small_distribution() {
        for items in 0..=17 {
            for records in 1..=4 {
                let mut bank = Pages::<u16, 4>::default();
                bank.reserve(records, items, 1, Budget(0)).unwrap();
                // Enumerate weak compositions, including empty records and
                // both extremes: maximum fragments and one long record.
                fn visit(bank: &Pages<u16, 4>, r: usize, i: usize) {
                    if r == 0 {
                        return;
                    }
                    for n in (if r == 1 { i } else { 0 })..=i {
                        let _pin = bank.save_iter(n, (0..).take(n));
                        visit(bank, r - 1, i - n);
                    }
                }
                visit(&bank, records, items);
                assert_eq!(bank.leaves.high_water(), bank.leaves.usage().1);
                assert_eq!(bank.branches.high_water(), bank.branches.usage().1);
            }
        }
    }

    #[test]
    fn width_never_increases_the_compact_byte_bound_or_chooses_wide_for_a_tie() {
        fn check<T>(records: usize, items: usize, versions: usize) {
            let w = GlyphWidth::choose::<T>(records, items, versions);
            let cost = |w: GlyphWidth| {
                w.charge::<T>(records as u128, items as u128, versions as u128, Budget(0))
            };
            assert!(cost(w) <= cost(GlyphWidth::Compact));
            if w == GlyphWidth::Wide {
                assert!(items / 128 < items / 32);
            }
        }
        for r in [1, 2, 31, 64, 2048] {
            for i in [0, 1, 31, 32, 127, 128, 129, r, 100 * r] {
                check::<u16>(r, i, 7);
                check::<skia_safe::Point>(r, i, 7);
            }
        }
        assert_eq!(GlyphWidth::choose::<u16>(1, 0, 7), GlyphWidth::Compact);
        assert_eq!(GlyphWidth::choose::<u16>(1, 4096, 7), GlyphWidth::Wide);
    }

    #[test]
    fn fragmented_glyph_readers_keep_their_chunks_across_growth_and_bank_drop() {
        for width in [GlyphWidth::Compact, GlyphWidth::Wide] {
            let w = width.items();
            let mut bank = GlyphBank::<u16>::new(width);
            let lens = [0, 1, w - 1, w, w + 1, 3 * w + 1];
            bank.reserve(lens.len(), lens.iter().sum(), 2, Budget(0))
                .unwrap();
            let save = |base| lens.map(|len| bank.save_iter(len, (base..).take(len)));
            let pins = save(17);
            let more = save(117);
            bank.reserve(2 * lens.len(), 10 * w, 3, Budget(80)).unwrap();
            drop(more);
            drop(bank);
            for (p, len) in pins.iter().zip(lens) {
                assert_eq!(p.len(), len);
                assert!((0..len).all(|i| *p.at(i) == 17 + i as u16));
            }
        }
    }
}

#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
#[test]
fn arena_growth_and_dense_first_exposure_heap_gate() {
    crate::tree::tests::heap_test(|c| {
        const N: usize = 8192;
        let mut a = Arena::<u32>::default();
        // Control and all 1M items have one fallible allocation. Fail it before
        // first use: no partially installed bank or capacity is left behind.
        (c.fail_next_reserve)();
        assert!(a.reserve(N, 128).is_err());
        assert_eq!(a.usage(), (0, 0));
        assert_eq!(c.count(|| a.reserve(N, 128).unwrap()), [1, 0, 0]);
        let mut pins = Vec::with_capacity(N);
        c.zero(
            "first exposure writes every item with a pinned reader per slot",
            || {
                pins.extend(
                    (0..N).map(|i| a.fill(|w| w.extend((0..128).map(|j| (i * 128 + j) as u32)))),
                );
            },
        );
        (c.fail_next_reserve)();
        assert!(a.reserve(2 * N, 128).is_err());
        assert_eq!(a.usage(), (N, N));
        assert_eq!(c.count(|| a.reserve(2 * N, 128).unwrap()), [1, 0, 0]);
        c.zero("read pinned generations, recycle and reuse", || {
            assert!(
                pins.iter()
                    .enumerate()
                    .all(|(i, p)| p[127] as usize == 128 * i + 127)
            );
            pins.clear();
            pins.extend((0..N).map(|_| a.fill(|w| w.push(99))));
            pins.clear();
        });
        let pin = a.fill(|w| w.push(42));
        let copy = c.zero("clone issued handle", || pin.clone());
        c.zero("release writer before final reader", || drop(a));
        c.zero("release shared handle", || drop(copy));
        assert_eq!(pin[..], [42]);
        assert_eq!(c.count(|| drop(pin)), [0, 0, 2]); // two runs, no separate control
    });
}

use super::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

#[repr(align(64))]
struct Counted<'a>(&'a AtomicUsize, usize);
impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn a_panicking_writer_returns_its_initialized_prefix_and_leaves_other_readers_alone() {
    let drops = AtomicUsize::new(0);
    let mut a = Arena::default();
    a.reserve(2, 3).unwrap();
    let pin = a.fill(|w| w.push(Counted(&drops, 11)));
    assert!(
        catch_unwind(AssertUnwindSafe(|| a.fill(|w| {
            w.push(Counted(&drops, 1));
            w.push(Counted(&drops, 2));
            panic!("interrupted iterator");
        })))
        .is_err()
    );
    assert_eq!(drops.load(Ordering::Relaxed), 2);
    let replacement = a.fill(|w| w.extend((0..3).map(|i| Counted(&drops, i))));
    assert!(replacement.as_ptr().is_aligned());
    assert!(a.reserve(usize::MAX, 3).is_err());
    assert_eq!(a.usage(), (2, 2));
    drop(a);
    assert_eq!(pin[0].1, 11);
    drop(pin);
    assert_eq!(replacement[2].1, 2);
    drop(replacement);
    assert_eq!(drops.load(Ordering::Relaxed), 6);
}

#[test]
fn unfinished_older_runs_and_concurrent_returns_remain_available_after_growth() {
    let mut a = Arena::default();
    a.reserve(3, 2).unwrap();
    let first = a.fill(|w| w.push(7u32));
    a.reserve(6, 2).unwrap();
    let others: [_; 5] = std::array::from_fn(|i| a.fill(|w| w.push(i as u32)));
    let copies = others.clone();
    std::thread::scope(|s| {
        s.spawn(move || drop(copies));
        drop(others)
    });
    let replaced: [_; 5] = std::array::from_fn(|i| a.fill(|w| w.extend([i as u32, 99])));
    assert_eq!(first[0], 7);
    assert_eq!(replaced[4][..], [4, 99]);
    assert_eq!(a.usage(), (6, 6));
}

#[test]
fn recursive_last_release_can_return_to_same_bank_after_its_writer_is_gone() {
    struct Node<'a> {
        child: Option<Ref<Node<'a>>>,
        value: Counted<'a>,
    }
    let drops = AtomicUsize::new(0);
    let mut a = Stock::default();
    a.reserve(3).unwrap();
    let make = |child, n| {
        a.put(Node {
            child,
            value: Counted(&drops, n),
        })
    };
    let root = make(Some(make(Some(make(None, 1)), 2)), 3);
    drop(a);
    let other = root.clone();
    std::thread::scope(|s| {
        s.spawn(move || {
            assert_eq!(other.child.as_ref().unwrap().value.1, 2);
            drop(other);
        });
        drop(root);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 3);
}

#[test]
fn credit_covers_actual_layout_even_for_aligned_singleton_growth() {
    fn check<T>(width: usize) {
        let g = Geometry::new::<T>(width).unwrap();
        for n in [1, 2, 127, 65536] {
            let charge = Arena::<T>::page_charge(n as u128, width as u128, Budget(0));
            assert!(charge >= g.layout(n).unwrap().size() as u128);
            assert!(charge >= n as u128 * g.layout(1).unwrap().size() as u128);
        }
    }
    for w in [1, 3, 128] {
        check::<u8>(w);
        check::<Counted>(w);
        check::<()>(w);
    }
}

#[test]
fn copies_share_a_single_bank_pin_until_both_writer_and_last_reader_are_gone() {
    let drops = AtomicUsize::new(0);
    let mut a = Arena::default();
    a.reserve(2, 1).unwrap();
    let slot = a.fill(|w| w.push(Counted(&drops, 9)));
    let copy = slot.clone();
    assert_eq!(a.inner.as_ref().unwrap().owners.load(Ordering::Relaxed), 2);
    a.reserve(4, 1).unwrap();
    let other = a.fill(|w| w.push(Counted(&drops, 11)));
    assert_eq!(a.inner.as_ref().unwrap().owners.load(Ordering::Relaxed), 3);
    std::thread::scope(|s| {
        s.spawn(move || drop(a));
        s.spawn(move || {
            assert_eq!(copy[0].1, 9);
            drop(copy);
            drop(other);
        });
        drop(slot);
    });
    assert_eq!(drops.load(Ordering::Relaxed), 2);
}

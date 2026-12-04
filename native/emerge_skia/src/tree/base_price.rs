//! Bill for a *fresh* live workspace. Price reservation extents, not
//! occupied lengths. This does not allocate or inspect any installed tree.
//! Keep calculations wide until the final comparison with the grant.
use super::*;

// A funded store pays a size class, not its packed payload. Include room
// for an aligned allocation header and page rounding. This is a storage
// credit, not a bound on allocator arena retention or on process RSS.
pub(super) fn allocation<const FUNDED: bool>(bytes: u128) -> u128 {
    if FUNDED && bytes != 0 {
        (bytes + 64).next_power_of_two().max(4096)
    } else {
        bytes
    }
}

pub(super) fn array<const FUNDED: bool, T>(n: u128) -> u128 {
    allocation::<FUNDED>(n * size_of::<T>() as u128)
}

// slotmap 1.1 uses a Vec initially containing just its sentinel. On growth
// try_reserve (not exact) also applies RawVec's minimum nonzero capacity.
fn cold_slots(n: u128, stride: usize) -> u128 {
    let min = match stride {
        1 => 8,
        2..=1024 => 4,
        _ => 1,
    };
    if n == 0 { 1 } else { (n + 1).max(min) }
}

pub(super) fn secondary<const FUNDED: bool, T>(n: u128) -> u128 {
    // Occupied { value: T, version: NonZeroU32 } | Vacant
    type Slot<T> = Option<(T, std::num::NonZeroU32)>;
    array::<FUNDED, Slot<T>>(cold_slots(n, size_of::<Slot<T>>()))
}

pub(super) fn secondary_field<const FUNDED: bool, S, T>(
    n: u128,
    _: fn(&S) -> &SecondaryMap<Key, T>,
) -> u128 {
    secondary::<FUNDED, T>(n)
}

pub(super) fn primary<const FUNDED: bool, T>(n: u128) -> u128 {
    // Occupied payload/free-list union followed by a version word.
    let align = align_of::<T>().max(align_of::<u32>());
    let stride = (size_of::<T>().max(4) + 4).next_multiple_of(align);
    allocation::<FUNDED>(cold_slots(n, stride) * stride as u128)
}

pub(super) fn pool<const FUNDED: bool, T>(slots: u128, blocks: u128) -> u128 {
    array::<FUNDED, T>(slots)
        + primary::<FUNDED, Range<usize>>(blocks)
        + array::<FUNDED, Range<usize>>(blocks + 1)
        + array::<FUNDED, (usize, Key)>(blocks)
}

// std/hashbrown: 1 empty bucket below 8, then at most 7/8 load.
// Include control bytes, the trailing SIMD group and alignment padding.
pub(super) fn hash<const FUNDED: bool, K, V>(n: u128) -> u128 {
    if n == 0 {
        return 0;
    }
    let buckets = if n < 4 {
        4
    } else if n < 8 {
        8
    } else {
        (n * 8 / 7).next_power_of_two()
    };
    allocation::<FUNDED>(
        array::<false, (K, V)>(buckets) + buckets + 2 * align_of::<(K, V)>().max(64) as u128,
    )
}

#[cfg(test)]
const COLD: bool = false;
#[cfg(test)]
mod tests {
    use super::*;

    // Slot layouts and cold growth are private to slotmap/RawVec. Compare the
    // estimate with actual consecutive payload addresses and allocated capacity
    // so a dependency/toolchain change does not silently stale the price.
    fn slot_layout<T: Default>() {
        let mut keys = SlotMap::<Key, T>::with_key();
        let mut map = SecondaryMap::<Key, T>::default();
        let a = keys.insert(T::default());
        let b = keys.insert(T::default());
        map.insert(a, T::default());
        map.insert(b, T::default());
        let stride = |l: &T, r: &T| {
            std::ptr::from_ref(l)
                .addr()
                .abs_diff(std::ptr::from_ref(r).addr()) as u128
        };
        let p = stride(&keys[a], &keys[b]);
        let s = stride(&map[a], &map[b]);
        for n in [0, 1, 2, 3, 7, 8, 15, 16, 31, 32, 63, 64, 127, 128, 513] {
            let mut keys = SlotMap::<Key, T>::with_key();
            keys.try_reserve(n).unwrap();
            let mut map = SecondaryMap::<Key, T>::default();
            map.try_set_capacity(n).unwrap();
            assert_eq!(
                primary::<COLD, T>(n as u128),
                (keys.capacity() + 1) as u128 * p
            );
            assert_eq!(
                secondary::<COLD, T>(n as u128),
                (map.capacity() + 1) as u128 * s
            );
        }
    }
    #[test]
    fn actual_slot_strides_sentinels_and_minimum_growth() {
        slot_layout::<u8>();
        slot_layout::<u64>();
        slot_layout::<Range<usize>>();
        slot_layout::<paint::ProjectionSlot>();
        slot_layout::<paint::Composition>();
        slot_layout::<paint::DrawPart>();
    }

    #[test]
    #[cfg(all(target_os = "linux", target_env = "gnu", target_arch = "x86_64"))]
    fn funded_class_covers_allocator_rounding_at_boundaries() {
        for p in [8, 12, 16, 20, 24] {
            for n in [
                (1usize << p) - 65,
                (1 << p) - 64,
                (1 << p) - 1,
                1 << p,
                (1 << p) + 1,
            ] {
                let allocation = Vec::<u8>::with_capacity(n);
                // The normal test binary uses the system allocator; pointer is live.
                let usable =
                    unsafe { libc::malloc_usable_size(allocation.as_ptr().cast_mut().cast()) };
                assert!(usable >= n);
                assert!(array::<true, u8>(n as u128) >= usable as u128);
            }
        }
        assert_eq!(array::<true, u8>(0), 0);
    }

    #[test]
    fn hash_bins_follow_the_allocated_table_not_just_live_entries() {
        for n in [
            1, 3, 4, 7, 8, 14, 15, 16, 28, 29, 56, 57, 112, 113, 1024, 1792, 1793,
        ] {
            let cap = HashMap::<u64, Key>::with_capacity(n).capacity();
            let buckets = (cap + 1).next_power_of_two() as u128;
            let payload = buckets * (size_of::<(u64, Key)>() + 1) as u128;
            assert!(
                (payload..=payload + 128).contains(&hash::<COLD, u64, Key>(n as u128)),
                "n={n}, capacity={cap}"
            );
        }
    }
}

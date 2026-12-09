//! A bank owns a list of nonmoving allocations. Each growth obtains **one**
//! run of equally sized slots, including their payload. Never-issued slots
//! have no Rust values, headers to initialize, or free-list nodes to visit.
//! The first run also contains the bank control. Each occupied slot, not
//! each clone, keeps the bank alive. Reading a slot never locks or consults
//! the writer. Scene readers retain their workspace grant.
use super::{Budget, pool, stock_count};
use std::{
    alloc::{Layout, alloc, dealloc},
    cell::UnsafeCell,
    fmt,
    marker::PhantomData,
    ops::Deref,
    ptr::{self, NonNull},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering, fence},
    },
};

type Address = NonNull<Header>;
#[derive(Copy, Clone)]
union Detail {
    len: usize,
    next: Option<Address>,
}
struct Header {
    shares: AtomicUsize,
    detail: UnsafeCell<Detail>,
}
struct Run {
    older: Option<NonNull<Run>>,
    previous_fresh: Option<NonNull<Run>>,
    count: usize,
    issued: usize,
}
#[derive(Clone, Copy)]
struct Geometry {
    slot: Layout,
    payload: usize,
    start: usize,
    align: usize,
    width: usize,
}
impl Geometry {
    fn new<T>(width: usize) -> Result<Self, String> {
        let values = Layout::array::<T>(width).map_err(pool::capacity_error)?;
        let (slot, payload) = Layout::new::<Header>()
            .extend(values)
            .map_err(pool::capacity_error)?;
        let slot = slot.pad_to_align();
        let (run, start) = Layout::new::<Run>()
            .extend(slot)
            .map_err(pool::capacity_error)?;
        Ok(Self {
            slot,
            payload,
            start,
            align: run.align(),
            width,
        })
    }
    fn layout(self, n: usize) -> Result<Layout, String> {
        let bytes = n
            .checked_mul(self.slot.size())
            .and_then(|b| b.checked_add(self.start))
            .ok_or_else(|| pool::capacity_error(()))?;
        Layout::from_size_align(bytes, self.align).map_err(pool::capacity_error)
    }
}
#[derive(Default)]
struct Lists {
    all: Option<NonNull<Run>>,
    fresh: Option<NonNull<Run>>,
    returned: Option<Address>,
    #[cfg(test)]
    used: usize,
    #[cfg(test)]
    peak: usize,
}
// Addresses are owned by Inner. Only the mutex owner accesses the lists and
// Run headers; issued payloads occupy disjoint regions of those allocations.
unsafe impl Send for Lists {}
struct Inner<T> {
    owners: AtomicUsize, // writer + one share per occupied slot
    lists: Mutex<Lists>,
    geo: Geometry,
    _type: PhantomData<T>,
}
// This owner is backed by the trailing control in the first allocation.
// A slot transfers its lifetime share to its final reader for reclamation.
struct Owner<T>(NonNull<Inner<T>>);
// As with a shared reader: the control never moves, lists are synchronized,
// and an issued value can be shared and eventually dropped on another thread.
unsafe impl<T: Send + Sync> Send for Owner<T> {}
unsafe impl<T: Send + Sync> Sync for Owner<T> {}
impl<T> Deref for Owner<T> {
    type Target = Inner<T>;
    fn deref(&self) -> &Inner<T> {
        unsafe { self.0.as_ref() }
    }
}
impl<T> Owner<T> {
    fn new(geo: Geometry, n: usize) -> Result<Self, String> {
        let (layout, control) = geo
            .layout(n)?
            .extend(Layout::new::<Inner<T>>())
            .map_err(pool::capacity_error)?;
        // Both regions are aligned, disjoint, and live until final release.
        unsafe {
            let base = NonNull::new(alloc(layout)).ok_or_else(|| pool::capacity_error(()))?;
            let run = base.cast::<Run>();
            run.write(Run {
                older: None,
                previous_fresh: None,
                count: n,
                issued: 0,
            });
            let bank = base.add(control).cast::<Inner<T>>();
            bank.write(Inner {
                owners: AtomicUsize::new(1),
                geo,
                lists: Mutex::new(Lists {
                    all: Some(run),
                    fresh: Some(run),
                    ..Default::default()
                }),
                _type: PhantomData,
            });
            Ok(Self(bank))
        }
    }
    fn pin_slot(&self) -> NonNull<Inner<T>> {
        if self.owners.fetch_add(1, Ordering::Relaxed) >= isize::MAX as usize {
            std::process::abort()
        }
        self.0
    }
}
impl<T> Drop for Owner<T> {
    fn drop(&mut self) {
        if self.owners.fetch_sub(1, Ordering::Release) != 1 {
            return;
        }
        fence(Ordering::Acquire);
        // All slot payload drops and mutex unlocks precede their owner
        // release. No handles or competing bank operations remain.
        unsafe {
            let inner = self.0.as_mut();
            let geo = inner.geo;
            let mut run = inner
                .lists
                .get_mut()
                .unwrap_or_else(|e| e.into_inner())
                .all
                .expect("initial run");
            ptr::drop_in_place(self.0.as_ptr());
            loop {
                let header = run.read();
                let layout = geo.layout(header.count).unwrap();
                if let Some(older) = header.older {
                    dealloc(run.as_ptr().cast(), layout);
                    run = older;
                } else {
                    let (first, _) = layout.extend(Layout::new::<Inner<T>>()).unwrap();
                    dealloc(run.as_ptr().cast(), first);
                    break;
                }
            }
        }
    }
}

pub(in crate::tree::paint) struct Arena<T> {
    inner: Option<Owner<T>>,
    pub(super) capacity: usize,
}
impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self {
            inner: None,
            capacity: 0,
        }
    }
}
impl<T> Arena<T> {
    // Keep the existing logical admission floor. In particular a cheap
    // untouched slab is not permission to promise more editor input. Also
    // cover the alignment and run header even for one-slot growths. All
    // operations here use wide arithmetic before an extent is admitted.
    fn credits(n: u128, width: u128, old_header: usize, b: Budget) -> u128 {
        let align = |v: u128, a: usize| v.div_ceil(a as u128) * a as u128;
        let a = align_of::<T>()
            .max(align_of::<Header>())
            .max(align_of::<Run>());
        let data = width * size_of::<T>() as u128;
        let slot = align(
            align(size_of::<Header>() as u128, align_of::<T>()) + data,
            a,
        );
        let single = align(size_of::<Run>() as u128, a) + slot;
        stock_count(n, b) * single.max(data + (old_header + 6 * size_of::<usize>()) as u128)
    }
    pub fn page_charge(n: u128, width: u128, b: Budget) -> u128 {
        Self::credits(n, width, size_of::<Vec<T>>(), b)
    }
    pub fn reserve(&mut self, n: usize, width: usize) -> Result<(), String> {
        if n <= self.capacity {
            return Ok(());
        }
        let Some(bank) = &self.inner else {
            self.inner = Some(Owner::new(Geometry::new::<T>(width)?, n)?);
            self.capacity = n;
            return Ok(());
        };
        assert_eq!(width, bank.geo.width);
        let count = n - self.capacity;
        let layout = bank.geo.layout(count)?;
        let mut lists = bank.lists.lock().unwrap();
        // Fallible like try_reserve_exact. Link only after successful allocation;
        // keep old handles, capacity and free lists intact on failure.
        unsafe {
            let run = NonNull::new(alloc(layout).cast::<Run>())
                .ok_or_else(|| pool::capacity_error(()))?;
            run.write(Run {
                older: lists.all,
                previous_fresh: lists.fresh,
                count,
                issued: 0,
            });
            lists.all = Some(run);
            lists.fresh = Some(run);
        }
        self.capacity = n;
        Ok(())
    }
    pub fn fill(&self, write: impl FnOnce(&mut Writer<'_, T>)) -> Chunk<T> {
        let bank = self.inner.as_ref().expect("admitted arena");
        let slot = {
            let mut lists = bank.lists.lock().unwrap();
            // Exactly one of: never issued, returned, or held by handles. A
            // pop is the unique transfer from free storage to a writer.
            unsafe {
                let slot = if let Some(slot) = lists.returned {
                    lists.returned = (*slot.as_ref().detail.get()).next;
                    slot
                } else {
                    let mut run = lists.fresh.expect("reserved immutable version");
                    let base = run.cast::<u8>();
                    let r = run.as_mut();
                    let offset = bank.geo.start + r.issued * bank.geo.slot.size();
                    r.issued += 1;
                    if r.issued == r.count {
                        lists.fresh = r.previous_fresh;
                    }
                    base.add(offset).cast()
                };
                slot.write(Header {
                    shares: AtomicUsize::new(1),
                    detail: UnsafeCell::new(Detail { len: 0 }),
                });
                #[cfg(test)]
                {
                    lists.used += 1;
                    lists.peak = lists.peak.max(lists.used);
                }
                slot
            }
        };
        let mut lease = Chunk {
            bank: bank.pin_slot(),
            slot,
        };
        write(&mut Writer(&mut lease));
        lease
    }
    #[cfg(any(test, feature = "bench-diagnostics"))]
    pub fn backing_floor(&self) -> usize {
        self.inner
            .as_ref()
            .map_or(0, |bank| self.capacity * bank.geo.slot.size())
    }
    #[cfg(test)]
    pub fn free_payload(&self) -> usize {
        let (used, total) = self.usage();
        self.inner
            .as_ref()
            .map_or(0, |bank| (total - used) * bank.geo.width * size_of::<T>())
    }
    #[cfg(test)]
    pub fn usage(&self) -> (usize, usize) {
        (
            self.inner
                .as_ref()
                .map_or(0, |b| b.lists.lock().unwrap().used),
            self.capacity,
        )
    }
    #[cfg(test)]
    pub fn high_water(&self) -> usize {
        self.inner
            .as_ref()
            .map_or(0, |b| b.lists.lock().unwrap().peak)
    }
}

pub(in crate::tree::paint) struct Chunk<T> {
    bank: NonNull<Inner<T>>,
    slot: Address,
}
// Raw addresses do not convey ownership to Rust. The slot keeps the allocation
// live; immutable slot sharing requires Sync, and the final drop may move to
// another thread, requiring Send. Never expose a mutable published payload.
unsafe impl<T: Send + Sync> Send for Chunk<T> {}
unsafe impl<T: Send + Sync> Sync for Chunk<T> {}
impl<T> Chunk<T> {
    fn geometry(&self) -> Geometry {
        unsafe { self.bank.as_ref() }.geo
    }
    fn values(&self) -> *mut T {
        unsafe {
            self.slot
                .cast::<u8>()
                .add(self.geometry().payload)
                .cast::<T>()
                .as_ptr()
        }
    }
    fn len(&self) -> usize {
        unsafe { (*self.slot.as_ref().detail.get()).len }
    }
}
impl<T> Deref for Chunk<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        // A published length never changes and every element in it is initialized.
        unsafe { std::slice::from_raw_parts(self.values(), self.len()) }
    }
}
impl<T: PartialEq> PartialEq for Chunk<T> {
    fn eq(&self, b: &Self) -> bool {
        self.slot == b.slot || **self == **b
    }
}
impl<T> Clone for Chunk<T> {
    fn clone(&self) -> Self {
        let n = unsafe { self.slot.as_ref() }
            .shares
            .fetch_add(1, Ordering::Relaxed);
        if n >= isize::MAX as usize {
            std::process::abort()
        }
        Self {
            bank: self.bank,
            slot: self.slot,
        }
    }
}
impl<T> Drop for Chunk<T> {
    fn drop(&mut self) {
        let h = unsafe { self.slot.as_ref() };
        if h.shares.fetch_sub(1, Ordering::Release) != 1 {
            return;
        }
        fence(Ordering::Acquire);
        // Adopt the share acquired by pin_slot. Keep it until the return lock
        // has been released, including when a payload destructor unwinds.
        let bank = Owner(self.bank);
        // Last reader, or unwinding a private writer. Drop children outside the
        // lock: they may return to this same bank. Publish free space *after* drop.
        unsafe {
            ptr::drop_in_place(ptr::slice_from_raw_parts_mut(self.values(), self.len()));
        }
        let mut lists = bank.lists.lock().unwrap();
        unsafe { (*h.detail.get()).next = lists.returned };
        lists.returned = Some(self.slot);
        #[cfg(test)]
        {
            lists.used -= 1;
        }
    }
}
pub(in crate::tree::paint) struct Writer<'a, T>(&'a mut Chunk<T>);
impl<T> Writer<'_, T> {
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn push(&mut self, v: T) {
        let c = &mut self.0;
        let n = c.len();
        assert!(n < c.geometry().width, "record exceeds admitted slot");
        // The private handle hasn't escaped fill(). Update len after each write
        // so unwinding a clone/iterator drops exactly the initialized prefix.
        unsafe {
            c.values().add(n).write(v);
            (*c.slot.as_ref().detail.get()).len = n + 1;
        }
    }
    pub fn extend(&mut self, values: impl IntoIterator<Item = T>) {
        values.into_iter().for_each(|v| self.push(v));
    }
}
// A scalar version uses exactly one element of the same slab machinery.
pub(in crate::tree::paint) struct Stock<T>(Arena<T>);
impl<T> Default for Stock<T> {
    fn default() -> Self {
        Self(Arena::default())
    }
}
impl<T> Stock<T> {
    #[cfg(any(test, feature = "bench-diagnostics"))]
    pub fn backing_floor(&self) -> usize {
        self.0.backing_floor()
    }
    pub fn charge(n: u128, b: Budget) -> u128 {
        Arena::<T>::credits(n, 1, 0, b)
    }
    pub fn reserve(&mut self, n: usize) -> Result<(), String> {
        self.0.reserve(n, 1)
    }
    pub fn put(&self, value: T) -> Ref<T> {
        Ref(self.0.fill(|w| w.push(value)))
    }
    pub fn issue(&self, write: impl FnOnce(&mut T)) -> Ref<T>
    where
        T: Default,
    {
        let mut v = T::default();
        write(&mut v);
        self.put(v)
    }
    #[cfg(test)]
    pub fn usage(&self) -> (usize, usize) {
        self.0.usage()
    }
    #[cfg(test)]
    pub fn high_water(&self) -> usize {
        self.0.high_water()
    }
}
pub(in crate::tree::paint) struct Ref<T>(Chunk<T>);
impl<T> Clone for Ref<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<T> Deref for Ref<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0[0]
    }
}
impl<T> Ref<T> {
    pub fn same(&self, b: &Self) -> bool {
        self.0.slot == b.0.slot
    }
}
impl<T: fmt::Debug> fmt::Debug for Ref<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}
impl<T: PartialEq> PartialEq for Ref<T> {
    fn eq(&self, b: &Self) -> bool {
        self.same(b) || **self == **b
    }
}

#[cfg(test)]
mod tests;

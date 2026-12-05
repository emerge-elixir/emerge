//! A bounded FIFO of exact callback values, shared across genuine app resets
//! on one attachment. Consecutive end insertions store only new suffix bytes.
//! No timers: consume and append prune the same five-second window as main.
use super::*;
use std::collections::VecDeque;
const TTL: Duration = Duration::from_secs(5);
const BYTES: usize = 2 * (LIMIT + 1);
const ENTRIES: usize = 4096;
pub(super) const CHARGE: usize = BYTES + ENTRIES * size_of::<Receipt>() + 1024;
struct Receipt {
    start: u64,
    len: usize,
    expires: Instant,
}
struct Journal {
    bytes: Box<[u8]>,
    pending: VecDeque<Receipt>,
    end: u64,
    sequence: u64,
}
pub(super) struct History {
    journal: Mutex<Journal>,
    _grant: storage::Grant,
}
impl History {
    pub fn new(funds: &mut storage::Allowance) -> Result<Arc<Self>, String> {
        let grant = funds.reserve(CHARGE)?;
        Ok(Arc::new(Self {
            journal: Mutex::new(Journal {
                bytes: vec![0; BYTES].into_boxed_slice(),
                pending: VecDeque::with_capacity(ENTRIES),
                end: 0,
                sequence: 0,
            }),
            _grant: grant,
        }))
    }
    pub fn consume(&self, value: &str, now: Instant) -> bool {
        let mut j = self.journal.lock().unwrap();
        j.prune(now);
        let Some(i) = j.pending.iter().position(|r| {
            if r.len != value.len() {
                return false;
            }
            let start = r.start as usize % BYTES;
            let split = r.len.min(BYTES - start);
            let (a, b) = value.as_bytes().split_at(split);
            j.bytes[start..start + split] == *a && j.bytes[..b.len()] == *b
        }) else {
            return false;
        };
        j.pending.drain(..=i);
        true
    }
    // Call before publishing or sending the edit. On refusal neither the
    // field nor its callback stream has advanced. Only the display appends.
    pub fn record(&self, previous: u64, value: &str, now: Instant) -> Result<u64, &'static str> {
        let mut j = self.journal.lock().unwrap();
        j.prune(now);
        let start = if previous == j.sequence {
            j.pending.back().map(|r| r.start)
        } else {
            None
        }
        .unwrap_or(j.end);
        let end = start
            .checked_add(value.len() as u64)
            .ok_or("editor receipt range exhausted")?;
        let floor = j.pending.front().map_or(j.end, |r| r.start);
        if end - floor > BYTES as u64 || j.pending.len() == ENTRIES {
            return Err("pending single-line callbacks exceed receipt capacity");
        }
        let sequence = j
            .sequence
            .checked_add(1)
            .ok_or("editor receipt range exhausted")?;
        let bytes = &value.as_bytes()[(j.end - start) as usize..];
        let at = j.end as usize % BYTES;
        let split = bytes.len().min(BYTES - at);
        let (a, b) = bytes.split_at(split);
        j.bytes[at..at + a.len()].copy_from_slice(a);
        j.bytes[..b.len()].copy_from_slice(b);
        j.pending.push_back(Receipt {
            start,
            len: value.len(),
            expires: now + TTL,
        });
        j.end = end;
        j.sequence = sequence;
        Ok(sequence)
    }
}
impl Journal {
    fn prune(&mut self, now: Instant) {
        while self.pending.front().is_some_and(|r| r.expires <= now) {
            self.pending.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry_and_capacity_refuse_whole_values_and_wrap_reuses_only_acknowledged_bytes() {
        let history = History::new(&mut storage::Quota::detached_inline().allowance()).unwrap();
        let now = Instant::now();
        let a = "a".repeat(LIMIT);
        let b = "b".repeat(LIMIT);
        let c = "c".repeat(LIMIT);
        history.record(0, &a, now).unwrap();
        history.record(0, &b, now).unwrap();
        assert!(history.record(0, &c, now).is_err());
        assert!(history.consume(&a, now));
        history.record(0, &c, now).unwrap(); // wraps through the old a region
        assert!(history.consume(&c, now + TTL - Duration::from_nanos(1)));
        assert!(!history.consume(&b, now)); // coalesced echo retired everything through c
        history.record(0, &a, now).unwrap();
        assert!(!history.consume(&a, now + TTL));
        for _ in 0..ENTRIES {
            history.record(0, "x", now + TTL).unwrap();
        }
        assert!(history.record(0, "y", now + TTL).is_err());
        assert!(history.consume("x", now + TTL));
        history.record(0, "y", now + TTL).unwrap();
    }
}

//! Lossless scratch for an explicit wire order. Consecutively assigned (or
//! reversed) sibling IDs often have a constant difference. No sorting,
//! prediction or lookup by ID: emit exactly the sequence the sender supplied.
use super::*;

pub(super) enum ChildIds {
    Run { first: u64, step: u64, len: u16 },
    // data[0..2] preserve the original run parameters. The rest are literal
    // IDs starting at the first mismatch. Never expand a long prefix in a
    // bounded NIF push, even if the very last ID breaks the run.
    Mixed { prefix: u16, data: Vec<u64> },
}
impl Default for ChildIds {
    fn default() -> Self {
        Self::Run {
            first: 0,
            step: 0,
            len: 0,
        }
    }
}
impl ChildIds {
    pub fn push(&mut self, id: u64, remaining: usize) -> Result<()> {
        match self {
            Self::Mixed { data, .. } => data.push(id),
            Self::Run { first, step, len } => {
                match *len {
                    0 => *first = id,
                    1 => *step = id.wrapping_sub(*first),
                    _ if first.wrapping_add(step.wrapping_mul(u64::from(*len))) != id => {
                        let mut data = Vec::new();
                        // At least two IDs preceded this mismatch, so the
                        // fallback never reserves more IDs than the wire.
                        data.try_reserve_exact(2 + remaining)
                            .map_err(pool::capacity_error)?;
                        data.extend([*first, *step, id]);
                        *self = Self::Mixed { prefix: *len, data };
                        return Ok(());
                    }
                    _ => (),
                }
                *len += 1; // wire count is u16
            }
        }
        Ok(())
    }
    pub fn ids(&self) -> (usize, impl Iterator<Item = u64> + '_) {
        let (first, step, len, tail) = match self {
            Self::Run { first, step, len } => (*first, *step, *len, &[][..]),
            Self::Mixed { prefix, data } => (data[0], data[1], *prefix, &data[2..]),
        };
        let run = (0..len).map(move |i| first.wrapping_add(step.wrapping_mul(u64::from(i))));
        (
            usize::from(len) + tail.len(),
            run.chain(tail.iter().copied()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(ids: &[u64], regular: bool) {
        let mut order = ChildIds::default();
        for (i, &id) in ids.iter().enumerate() {
            order.push(id, ids.len() - i).unwrap();
        }
        assert_eq!(matches!(order, ChildIds::Run { .. }), regular);
        let (len, decoded) = order.ids();
        assert_eq!(len, ids.len());
        assert!(decoded.eq(ids.iter().copied()));
    }

    #[test]
    fn prefix_and_literal_tail_preserve_the_entire_wire_order() {
        // Even invalid duplicates/zero must reach normal tree validation.
        for ids in [&[][..], &[0], &[3, 3, 3], &[0, u64::MAX, u64::MAX - 1]] {
            check(ids, true);
        }
        check(&[1, 3, 6, 8, 1, 0], false);
        let mut ids = (1..=u64::from(u16::MAX)).rev().collect::<Vec<_>>();
        check(&ids, true);
        *ids.last_mut().unwrap() = u64::MAX;
        check(&ids, false);
    }
}

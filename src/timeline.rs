//! Logical timeline dispatcher (from integration/atto-logical-events-v1).
//!
//! Merged into attos-volucro as a module: the foundation crate is std
//! (TenantRegistry uses Vec), so the original crate-level #![no_std]
//! cannot be retained at crate root. The Timeline code itself uses only
//! core types and remains no-unsafe; see crate-level #![forbid(unsafe_code)].
//! Trusted dispatcher for one logical timeline. No host clock or allocator.

#[derive(Debug, PartialEq, Eq)]
pub enum Reject {
    Past,
    Full,
    Exhausted,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Event<T> {
    pub tick: u64,
    pub sequence: u64,
    pub target: T,
}

/// Keep targets in trusted memory. Use opaque domain handles, never guest IDs.
/// N bounds pending events. Insert costs O(N), dispatch costs O(1).
pub struct Timeline<T, const N: usize> {
    // Descending keys, so the earliest event occupies the last live slot.
    slots: [Option<Event<T>>; N],
    len: usize,
    now: u64,
    next: u64,
    dispatched: u64,
}

impl<T, const N: usize> Default for Timeline<T, N> {
    fn default() -> Self {
        Self {
            slots: core::array::from_fn(|_| None),
            len: 0,
            now: 0,
            next: 0,
            dispatched: 0,
        }
    }
}

impl<T, const N: usize> Timeline<T, N> {
    pub fn now(&self) -> u64 {
        self.now
    }

    /// Failed admission returns ownership without consuming a sequence.
    pub fn admit(&mut self, tick: u64, target: T) -> Result<u64, (Reject, T)> {
        if tick < self.now {
            return Err((Reject::Past, target));
        }
        if self.len == N {
            return Err((Reject::Full, target));
        }
        let sequence = self.next;
        let Some(next) = sequence.checked_add(1) else {
            return Err((Reject::Exhausted, target));
        };
        let mut i = self.len;
        while i > 0 && self.slots[i - 1].as_ref().unwrap().tick <= tick {
            self.slots[i] = self.slots[i - 1].take();
            i -= 1;
        }
        self.slots[i] = Some(Event { tick, sequence, target });
        self.len += 1;
        self.next = next;
        Ok(sequence)
    }

    /// Return the contiguous delivery ordinal and the original admission key.
    pub fn dispatch(&mut self) -> Option<(u64, Event<T>)> {
        self.len = self.len.checked_sub(1)?;
        let event = self.slots[self.len].take().unwrap();
        self.now = event.tick;
        let ordinal = self.dispatched;
        self.dispatched += 1; // bounded by successful admissions
        Some((ordinal, event))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundaries() {
        let mut q = Timeline::<_, 1>::default();
        q.next = u64::MAX - 1;
        assert_eq!(q.admit(u64::MAX, 1), Ok(u64::MAX - 1));
        assert_eq!(q.admit(u64::MAX, 2), Err((Reject::Full, 2)));
        assert_eq!(q.dispatch().unwrap().1.target, 1);
        assert_eq!(q.admit(0, 3), Err((Reject::Past, 3)));
        assert_eq!(q.admit(u64::MAX, 4), Err((Reject::Exhausted, 4)));
        assert_eq!(q.dispatch(), None);
        assert_eq!(q.now(), u64::MAX);
        assert_eq!(Timeline::<_, 0>::default().admit(0, 0), Err((Reject::Full, 0)));
    }

    #[test]
    fn compare_all_eight_action_traces_with_unsorted_model() {
        for mut trace in 0..65536 {
            let mut q = Timeline::<_, 3>::default();
            let mut model = [None; 3];
            let (mut now, mut next, mut sent) = (0, 0, 0);
            for target in 0..8 {
                let tick = trace % 4;
                trace /= 4;
                if tick == 3 {
                    let expected = model.iter().flatten().min().copied();
                    let actual = q.dispatch();
                    if let Some((t, s, v)) = expected {
                        let i = model.iter().position(|x| *x == expected).unwrap();
                        model[i] = None;
                        assert_eq!(actual, Some((sent, Event { tick: t, sequence: s, target: v })));
                        now = t;
                        sent += 1;
                    } else {
                        assert_eq!(actual, None);
                    }
                } else {
                    let result = q.admit(tick, target);
                    if tick < now {
                        assert_eq!(result, Err((Reject::Past, target)));
                    } else if let Some(slot) = model.iter_mut().find(|x| x.is_none()) {
                        *slot = Some((tick, next, target));
                        assert_eq!(result, Ok(next));
                        next += 1;
                    } else {
                        assert_eq!(result, Err((Reject::Full, target)));
                    }
                }
                assert_eq!(q.now(), now);
            }
        }
    }
}

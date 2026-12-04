//! Hybrid logical clock (ADR-004).
//!
//! A timestamp is the wall time in milliseconds, shifted left by 16 bits, plus a counter.
//! The order of (timestamp, device) is the same total order on each device.

use crate::{Error, Result};

/// The maximum time in milliseconds that a remote timestamp can be ahead of the local clock.
/// A device with a clock far in the future could otherwise win each field.
pub const MAX_AHEAD_MS: u64 = 60_000;

/// A source of wall time in milliseconds since 1970.
pub type Clock = Box<dyn Fn() -> u64 + Send>;

/// The time and the device of a change. The derived order is (ts, dev).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Stamp {
    pub ts: u64,
    pub dev: u64,
}

/// The wall time in milliseconds of a timestamp.
pub fn wall_ms(ts: u64) -> u64 {
    ts >> 16
}

pub(crate) struct Hlc {
    last: u64,
    pub(crate) dev: u64,
    clock: Clock,
}

impl Hlc {
    pub(crate) fn new(dev: u64, last: u64, clock: Clock) -> Self {
        Hlc { last, dev, clock }
    }

    /// The wall time of the local clock in milliseconds.
    pub(crate) fn wall_now(&self) -> u64 {
        (self.clock)()
    }

    /// A new stamp, larger than each stamp that this clock gave or observed.
    pub(crate) fn now(&mut self) -> Stamp {
        let phys = (self.clock)() << 16;
        self.last = if phys > self.last { phys } else { self.last + 1 };
        Stamp { ts: self.last, dev: self.dev }
    }

    /// The largest timestamp that this clock gave or observed.
    pub(crate) fn last(&self) -> u64 {
        self.last
    }

    /// Refuses a remote timestamp that is too far ahead of the local clock.
    pub(crate) fn check(&self, remote: u64) -> Result<()> {
        let local = (self.clock)();
        let w = wall_ms(remote);
        if w > local + MAX_AHEAD_MS {
            return Err(Error::ClockAhead { ahead_ms: w - local, limit_ms: MAX_AHEAD_MS });
        }
        Ok(())
    }

    /// Moves the clock forward to a remote timestamp that `check` accepted.
    pub(crate) fn observe(&mut self, remote: u64) {
        if remote > self.last {
            self.last = remote;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn hlc(t: &Arc<AtomicU64>) -> Hlc {
        let t = t.clone();
        Hlc::new(7, 0, Box::new(move || t.load(Ordering::SeqCst)))
    }

    #[test]
    fn stamps_increase_also_when_the_clock_stops_or_goes_back() {
        let t = Arc::new(AtomicU64::new(1_000));
        let mut h = hlc(&t);
        let a = h.now();
        let b = h.now();
        t.store(900, Ordering::SeqCst);
        let c = h.now();
        assert!(a < b && b < c);
        assert_eq!(wall_ms(c.ts), 1_000);
        t.store(2_000, Ordering::SeqCst);
        assert_eq!(wall_ms(h.now().ts), 2_000);
    }

    #[test]
    fn a_remote_stamp_moves_the_clock_forward_inside_the_limit() {
        let t = Arc::new(AtomicU64::new(1_000_000));
        let mut h = hlc(&t);
        let remote = (1_000_000 + MAX_AHEAD_MS) << 16;
        h.check(remote).unwrap();
        h.observe(remote);
        assert!(h.now().ts > remote);
        let far = (1_000_000 + MAX_AHEAD_MS + 1) << 16;
        assert!(matches!(h.check(far), Err(Error::ClockAhead { .. })));
    }
}

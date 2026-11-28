//! The system clock: the adapter of the clock port that reads the wall clock.
//!
//! This is the one place the workspace reads `SystemTime`; the core stays pure and gets its time
//! through the [`Clock`] port.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use agent2ui_domain::Timestamp;
use agent2ui_ports::Clock;

/// The wall clock.
///
/// A system clock set before the Unix epoch reads as the epoch itself. It can step backwards when
/// the host adjusts it; the suite's check is on a short interval.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or(Duration::ZERO),
        )
    }
}

#[cfg(test)]
mod tests {
    use agent2ui_testkit::clock_conformance;

    use super::*;

    #[test]
    fn it_conforms() {
        clock_conformance(&SystemClock);
    }

    #[test]
    fn it_says_a_time_after_2026() {
        assert!(SystemClock.now() > Timestamp::from_secs(1_767_225_600));
        assert_eq!(
            SystemClock.now().to_iso8601().len(),
            "2026-02-02T15:17:00Z".len()
        );
    }
}

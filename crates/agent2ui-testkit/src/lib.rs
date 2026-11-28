//! Conformance suites and fixtures for the agent2ui ports.
//!
//! An adapter of a port calls the suite of that port in its own tests; one suite, every
//! adapter. Fixtures here (a fixed clock, a recording sink) are what the core's tests use.
//!
//! **Skeleton.** The suites below check only what the contracts say so far; they grow with the
//! ports in the next change.

use std::time::Duration;

use agent2ui_ports::{Catalogue, Clock, RendererSink};

/// A clock that always says the same time.
#[derive(Debug, Clone, Copy)]
pub struct FixedClock(pub Duration);

impl Clock for FixedClock {
    fn now(&self) -> Duration {
        self.0
    }
}

/// A sink that keeps every patch it was given, in order.
#[derive(Debug)]
pub struct RecordingSink<P> {
    /// The patches applied so far.
    pub applied: Vec<P>,
}

impl<P> Default for RecordingSink<P> {
    fn default() -> Self {
        Self {
            applied: Vec::new(),
        }
    }
}

impl<P> RendererSink for RecordingSink<P> {
    type Patch = P;
    type Error = std::convert::Infallible;

    fn apply(&mut self, patch: P) -> Result<(), Self::Error> {
        self.applied.push(patch);
        Ok(())
    }
}

/// Conformance of a [`Clock`]: time does not go backwards.
pub fn clock_conformance(clock: &impl Clock) {
    let first = clock.now();
    let second = clock.now();
    assert!(second >= first, "the clock went backwards");
}

/// Conformance of a [`Catalogue`]: the answer for a name is stable.
pub fn catalogue_conformance(catalogue: &impl Catalogue, name: &str) {
    assert_eq!(
        catalogue.supports(name),
        catalogue.supports(name),
        "the catalogue changed its answer for {name}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fixed_clock_conforms() {
        clock_conformance(&FixedClock(Duration::from_secs(5)));
    }

    #[test]
    fn the_recording_sink_keeps_order() {
        let mut sink = RecordingSink::default();
        sink.apply(1).unwrap_or_default();
        sink.apply(2).unwrap_or_default();
        assert_eq!(sink.applied, vec![1, 2]);
    }
}

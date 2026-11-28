//! Conformance suites and fixtures for the agent2ui ports.
//!
//! An adapter of a port calls the suite of that port in its own tests; one suite, every
//! adapter. Fixtures here (a fixed clock, a recording sink) are what the core's tests use.
//!
//! **Skeleton.** The suites below check only what the contracts say so far; they grow with the
//! ports in the next change.

use std::sync::{Mutex, PoisonError};

use agent2ui_domain::{Timestamp, ViewPatch};
use agent2ui_ports::{Catalogue, Clock, RendererSink};

/// A clock that always says the same time.
#[derive(Debug, Clone, Copy)]
pub struct FixedClock(pub Timestamp);

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// A sink that keeps every patch it was given, in order.
#[derive(Debug, Default)]
pub struct RecordingSink {
    applied: Mutex<Vec<ViewPatch>>,
}

impl RecordingSink {
    /// The patches applied so far, in order.
    pub fn applied(&self) -> Vec<ViewPatch> {
        self.applied
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl RendererSink for RecordingSink {
    fn apply(&self, patch: &ViewPatch) {
        self.applied
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(patch.clone());
    }
}

/// Conformance of a [`Clock`]: time does not go backwards.
pub fn clock_conformance(clock: &impl Clock) {
    let first = clock.now();
    let second = clock.now();
    assert!(second >= first, "the clock went backwards");
}

/// Conformance of a [`Catalogue`]: a known kind has a spec, an unknown kind has none, and the
/// answers are stable. `known` must be a kind of the catalogue; `unknown` must not be.
pub fn catalogue_conformance(catalogue: &impl Catalogue, known: &str, unknown: &str) {
    let spec = catalogue.spec(known);
    assert!(spec.is_some(), "the catalogue has no spec for {known}");
    assert_eq!(
        spec,
        catalogue.spec(known),
        "the catalogue changed its answer for {known}"
    );
    assert!(
        catalogue.spec(unknown).is_none(),
        "the catalogue has a spec for {unknown}"
    );
}

/// Conformance of a [`RendererSink`]: patches are applied in the order given. `applied` reads
/// back what the sink was given, from the start.
pub fn sink_conformance<S: RendererSink>(sink: &S, applied: impl Fn(&S) -> Vec<ViewPatch>) {
    let first = ViewPatch("first".into());
    let second = ViewPatch("second".into());
    sink.apply(&first);
    sink.apply(&second);
    assert_eq!(
        applied(sink),
        vec![first, second],
        "the sink did not keep the patches in order"
    );
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_fixed_clock_conforms() {
        clock_conformance(&FixedClock(Timestamp(Duration::from_secs(5))));
    }

    #[test]
    fn the_recording_sink_conforms() {
        sink_conformance(&RecordingSink::default(), RecordingSink::applied);
    }
}

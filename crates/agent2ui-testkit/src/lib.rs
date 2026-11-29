//! Conformance suites and fixtures for the agent2ui ports.
//!
//! An adapter of a port calls the suite of that port in its own tests; one suite, every
//! adapter.
//!
//! | Port | Suite | Fake |
//! |---|---|---|
//! | `Inbound` | [`run_conformance`] and the macro [`inbound_conformance!`], over the golden sequences in `fixtures/v1_0/` | [`MemoryInbound`], a naive core |
//! | `RendererSink` | [`sink_conformance`] | [`FakeRenderer`], which folds patches into a view per surface |
//! | `Clock` | [`clock_conformance`] | [`FixedClock`] |
//! | `Catalogue` | [`catalogue_conformance`] | the adapter's own |

mod cell;
mod inbound;

use agent2ui_domain::{Timestamp, ViewPatch};
use agent2ui_ports::{Catalogue, Clock, RendererSink};

pub use inbound::{FakeRenderer, MemoryInbound, RenderCall, golden, run_conformance};

/// A clock that always says the same time.
#[derive(Debug, Clone, Copy)]
pub struct FixedClock(pub Timestamp);

impl FixedClock {
    /// The time the suite's cores are given: `2026-02-02T15:17:00Z`.
    pub const SUITE: Timestamp = Timestamp::from_secs(1_770_045_420);
}

impl Clock for FixedClock {
    fn now(&self) -> Timestamp {
        self.0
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
    let again = catalogue.spec(known);
    assert_eq!(
        spec.map(|s| (s.required(), s.edit(), s.check().is_some())),
        again.map(|s| (s.required(), s.edit(), s.check().is_some())),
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
    let patch = |revision| ViewPatch {
        surface_id: agent2ui_domain::SurfaceId::new("conformance"),
        revision,
        upserted: Vec::new(),
        removed: Vec::new(),
        root_id: None,
        read_only: false,
        deleted: false,
    };
    let (first, second) = (patch(1), patch(2));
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
    use super::*;

    #[test]
    fn the_fixed_clock_conforms_and_says_the_suite_time() {
        clock_conformance(&FixedClock(FixedClock::SUITE));
        assert_eq!(FixedClock::SUITE.to_iso8601(), "2026-02-02T15:17:00Z");
    }

    #[test]
    fn the_fake_renderer_conforms_as_a_sink() {
        sink_conformance(&FakeRenderer::new(), FakeRenderer::patches);
    }
}

//! The agent2ui engine: the adapter of the inbound port.
//!
//! The engine is pure: it does no I/O and needs no async runtime. It reaches the world only
//! through the ports of `agent2ui-ports`, handed to it at construction.
//!
//! **Skeleton.** The engine only forwards patches to its sink today; it resolves agent messages
//! into patches, and implements `Inbound`, in the next change.

use agent2ui_domain::ViewPatch;
use agent2ui_ports::{Clock, RendererSink};

/// The engine, generic over its outbound ports.
#[derive(Debug)]
pub struct Engine<S, C> {
    sink: S,
    clock: C,
}

impl<S: RendererSink, C: Clock> Engine<S, C> {
    /// An engine that writes to `sink` and reads time from `clock`.
    pub fn new(sink: S, clock: C) -> Self {
        Self { sink, clock }
    }

    /// Forward one patch to the sink.
    pub fn publish(&self, patch: &ViewPatch) {
        self.sink.apply(patch);
    }

    /// The engine's clock.
    pub fn clock(&self) -> &C {
        &self.clock
    }

    /// The engine's sink.
    pub fn sink(&self) -> &S {
        &self.sink
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use agent2ui_domain::Timestamp;
    use agent2ui_testkit::{FixedClock, RecordingSink};

    use super::*;

    #[test]
    fn published_patches_reach_the_sink_in_order() {
        let engine = Engine::new(
            RecordingSink::default(),
            FixedClock(Timestamp(Duration::ZERO)),
        );
        engine.publish(&ViewPatch("a".into()));
        engine.publish(&ViewPatch("b".into()));
        assert_eq!(
            engine.sink().applied(),
            vec![ViewPatch("a".into()), ViewPatch("b".into())]
        );
    }
}

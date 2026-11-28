//! The ports of agent2ui: the traits the core and its adapters meet at.
//!
//! A port is a trait in this crate and nothing else: no implementation type appears in a
//! signature, and no async runtime is required. The types a port moves are associated types, so
//! an adapter picks its own; the domain's protocol types are bound here when they land.
//! Conformance suites for every port live in `agent2ui-testkit`.
//!
//! **Skeleton.** The traits below name the contracts; the implementation lands in the next change.

use std::time::Duration;

/// Inbound port: how an agent's messages and a person's input reach the engine.
///
/// Contract to come: `receive` applies one agent message in order and is idempotent for a
/// message it has already applied; `edit_input` records a person's edit of an input and
/// `submit_action` reports an action the person took, both against a surface the engine knows.
pub trait Inbound {
    /// A message from the agent.
    type Message;
    /// A person's edit of an input.
    type Edit;
    /// An action a person took.
    type Action;
    /// The error of this adapter.
    type Error;

    /// Apply one message from the agent.
    fn receive(&mut self, message: Self::Message) -> Result<(), Self::Error>;
    /// Record a person's edit of an input.
    fn edit_input(&mut self, edit: Self::Edit) -> Result<(), Self::Error>;
    /// Report an action a person took.
    fn submit_action(&mut self, action: Self::Action) -> Result<(), Self::Error>;
}

/// Outbound port: where resolved view patches go, normally the app's renderer.
///
/// Contract to come: patches are applied in the order given, and a patch that fails leaves the
/// view as it was.
pub trait RendererSink {
    /// A resolved change of the view.
    type Patch;
    /// The error of this adapter.
    type Error;

    /// Apply one patch to the rendered view.
    fn apply(&mut self, patch: Self::Patch) -> Result<(), Self::Error>;
}

/// Outbound port: the time, so the core stays pure.
///
/// Contract to come: `now` never goes backwards within one process.
pub trait Clock {
    /// The time since the Unix epoch.
    fn now(&self) -> Duration;
}

/// Outbound port: the catalogue of components a renderer can draw.
///
/// Contract to come: the answer for a name does not change while an engine holds the catalogue.
pub trait Catalogue {
    /// Whether the renderer can draw the component of this name.
    fn supports(&self, component: &str) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Zero;
    impl Clock for Zero {
        fn now(&self) -> Duration {
            Duration::ZERO
        }
    }

    #[test]
    fn a_port_can_be_used_as_a_trait_object() {
        let clock: &dyn Clock = &Zero;
        assert_eq!(clock.now(), Duration::ZERO);
    }
}

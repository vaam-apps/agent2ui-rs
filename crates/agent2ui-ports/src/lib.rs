//! The ports of agent2ui: the traits the core and its adapters meet at.
//!
//! A port is a trait in this crate and nothing else: no implementation type appears in a
//! signature. The types a port moves are those of `agent2ui-domain`. Every port is `Send + Sync`
//! with `&self` methods, so one engine can be shared; an adapter keeps its own state behind
//! interior mutability. The engine is synchronous: the adapter owns any async edge (a runtime, a
//! channel) and the ports never ask for one. Conformance suites for every port live in
//! `agent2ui-testkit`.
//!
//! **Skeleton.** The traits name the contracts over placeholder domain types; the engine lands in
//! the next change.

use agent2ui_domain::{
    ComponentId, ComponentSpec, Message, RendererMessage, SurfaceId, Timestamp, Value, ViewPatch,
};

/// Inbound port: how an agent's messages and a person's input reach the engine.
///
/// One port serves both sides, the agent's and the person's. The engine is synchronous; a
/// transport adapter that is async calls these from its own tasks. Errors are not returned as a
/// `Result`: every method returns the [`RendererMessage`]s to send back, and a refusal is one of
/// them (an error message), so a transport sends back what the protocol says and nothing else.
///
/// Contract to come: `receive` applies one agent message in order.
pub trait Inbound: Send + Sync {
    /// Apply one message from the agent; returns what to send back.
    fn receive(&self, message: &Message) -> Vec<RendererMessage>;

    /// A person edited an input: `value` is the whole new value of the component.
    fn edit_input(
        &self,
        surface: &SurfaceId,
        component: &ComponentId,
        value: Value,
    ) -> Vec<RendererMessage>;

    /// A person pressed a component. `action` names the action; `None` means the component's own
    /// declared action.
    fn submit_action(
        &self,
        surface: &SurfaceId,
        component: &ComponentId,
        action: Option<&str>,
    ) -> Vec<RendererMessage>;
}

/// Outbound port: where resolved view patches go, normally the app's renderer.
///
/// The call is synchronous and returns nothing: a renderer hands the patch on (to a stream, to the
/// UI thread) and returns. `apply` must not call back into the core. The adapter owns any async
/// edge.
///
/// Contract to come: patches are applied in the order given.
pub trait RendererSink: Send + Sync {
    /// Apply one patch to the rendered view.
    fn apply(&self, patch: &ViewPatch);
}

/// Outbound port: the time, so the core stays pure.
///
/// Contract to come: `now` never goes backwards within one process.
pub trait Clock: Send + Sync {
    /// The current time.
    fn now(&self) -> Timestamp;
}

/// Outbound port: the catalogue of components a renderer can draw, and their rules.
///
/// Contract to come: the answer for a kind does not change while an engine holds the catalogue.
pub trait Catalogue: Send + Sync {
    /// The rules of the component kind, or `None` when the catalogue has no such kind.
    fn spec(&self, kind: &str) -> Option<&ComponentSpec>;
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    struct Zero;
    impl Clock for Zero {
        fn now(&self) -> Timestamp {
            Timestamp(Duration::ZERO)
        }
    }

    #[test]
    fn a_port_can_be_used_as_a_shared_trait_object() {
        let clock: std::sync::Arc<dyn Clock> = std::sync::Arc::new(Zero);
        assert_eq!(clock.now(), Timestamp(Duration::ZERO));
    }
}

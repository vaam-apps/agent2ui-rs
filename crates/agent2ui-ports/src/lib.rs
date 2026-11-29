//! The ports of agent2ui: the traits the core and its adapters meet at.
//!
//! A port is a trait in this crate and nothing else: no implementation type appears in a
//! signature. The types a port moves are those of `agent2ui-domain`. Every port has `&self` methods.
//! The driven ports ([`RendererSink`], [`Clock`], [`Catalogue`]) are `Send + Sync`; an adapter keeps its own state
//! behind interior mutability that needs no lock of `std`'s. [`Inbound`] is `Send` only: the engine keeps its state in
//! plain cells with no lock, so it moves between threads and is not shared by them (ADR 0002); a host that shares one
//! puts its own lock around it. The engine is synchronous: the adapter owns any async edge (a runtime, a
//! channel) and the ports never ask for one. Conformance suites for every port live in
//! `agent2ui-testkit`.
//!
//! | Port | Direction | Implemented by |
//! |---|---|---|
//! | [`Inbound`] | driving: transports and the UI call it | the engine, `agent2ui-core` |
//! | [`RendererSink`] | driven: the engine calls it to draw | the app's renderer |
//! | [`Clock`] | driven: the engine reads the time | `agent2ui-clock`, or a fixed clock in tests |
//! | [`Catalogue`] | driven: the engine judges components | `agent2ui-catalogue` |
//!
//! Each trait is also implemented for `Arc<T>` of an implementation, so a host can keep a handle
//! to the renderer it gave the engine.

use std::sync::Arc;

use agent2ui_domain::view::Value;
use agent2ui_domain::{
    ComponentId, ComponentSpec, Message, RendererMessage, SurfaceId, Timestamp, ViewPatch,
};

/// Inbound port: how an agent's messages and a person's input reach the engine.
///
/// One port serves both sides, the agent's and the person's. The engine is synchronous; a
/// transport adapter that is async calls these from its own tasks. Errors are not returned as a
/// `Result`: every method returns the [`RendererMessage`]s to send back to the agent, and a
/// refusal is one of them (an `error` message), so a transport sends back what the protocol says
/// and nothing else.
///
/// Contract: [`Inbound::receive`] applies one agent message, in the order given. A message of a
/// version other than `1.0`, an `updateComponents`, `updateDataModel` or `deleteSurface` for a surface
/// that does not exist, or a `createSurface` for one that already exists is refused, and a refused message changes nothing.
pub trait Inbound: Send {
    /// Apply one message from the agent; returns what to send back.
    fn receive(&self, message: &Message) -> Vec<RendererMessage>;

    /// Apply a batch, in order, and return everything to send back.
    fn receive_all(&self, messages: &[Message]) -> Vec<RendererMessage> {
        messages
            .iter()
            .flat_map(|message| self.receive(message))
            .collect()
    }

    /// Apply one message the caller no longer needs. It behaves exactly as [`Inbound::receive`];
    /// an implementation may move the message's components and values into its state instead of
    /// copying them, so a transport that decoded the message itself should prefer this. The default
    /// borrows.
    fn receive_owned(&self, message: Message) -> Vec<RendererMessage> {
        self.receive(&message)
    }

    /// Apply a batch the caller no longer needs, in order, as [`Inbound::receive_owned`] does for
    /// one message.
    fn receive_all_owned(&self, messages: Vec<Message>) -> Vec<RendererMessage> {
        messages
            .into_iter()
            .flat_map(|message| self.receive_owned(message))
            .collect()
    }

    /// A person edited an input or chose an option: `value` is the whole new value of the
    /// component. The engine keeps it, and sends nothing back to the renderer for the component
    /// the person just edited (no echo). It returns an `error` for a surface or component that
    /// does not exist, a component with nothing to edit, or a read-only surface.
    fn edit_input(
        &self,
        surface: &SurfaceId,
        component: &ComponentId,
        value: Value,
    ) -> Vec<RendererMessage>;

    /// A person pressed a component. The caller says only what the person did; the engine builds
    /// the `action` from its own data model, so the context is what the surface held at this
    /// moment.
    ///
    /// `action` is the name the component declares (`action.event.name`, or the catalogue's
    /// `actionId`); `None` means the component's own declared action. A name the component does
    /// not declare is refused.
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
/// UI thread) and returns. `apply` must not call back into the core: the engine refuses such a
/// call with an `error` message instead of deadlocking, but the renderer should not make it, nor
/// block on another thread that does.
///
/// Contract: patches are applied in the order given, and the revisions of one surface grow by one
/// from 1 (a surface made again after a delete continues the numbering).
pub trait RendererSink: Send + Sync {
    /// Apply one patch to the surface it names.
    fn apply(&self, patch: &ViewPatch);
}

/// Outbound port: the time, so the core stays pure.
///
/// Contract: `now` never goes backwards within one process.
pub trait Clock: Send + Sync {
    /// The current time.
    fn now(&self) -> Timestamp;
}

/// Outbound port: the catalogue of components a renderer can draw, and their rules.
///
/// Contract: the answer for a kind does not change while an engine holds the catalogue, and a
/// kind it does not name is `None` (the component is then drawn as unknown, never dropped).
pub trait Catalogue: Send + Sync {
    /// The rules of the component kind, or `None` when the catalogue has no such kind.
    fn spec(&self, kind: &str) -> Option<&ComponentSpec>;
}

impl<T: Inbound + Sync + ?Sized> Inbound for Arc<T> {
    fn receive(&self, message: &Message) -> Vec<RendererMessage> {
        (**self).receive(message)
    }

    fn receive_all(&self, messages: &[Message]) -> Vec<RendererMessage> {
        (**self).receive_all(messages)
    }

    fn receive_owned(&self, message: Message) -> Vec<RendererMessage> {
        (**self).receive_owned(message)
    }

    fn receive_all_owned(&self, messages: Vec<Message>) -> Vec<RendererMessage> {
        (**self).receive_all_owned(messages)
    }

    fn edit_input(
        &self,
        surface: &SurfaceId,
        component: &ComponentId,
        value: Value,
    ) -> Vec<RendererMessage> {
        (**self).edit_input(surface, component, value)
    }

    fn submit_action(
        &self,
        surface: &SurfaceId,
        component: &ComponentId,
        action: Option<&str>,
    ) -> Vec<RendererMessage> {
        (**self).submit_action(surface, component, action)
    }
}

impl<T: RendererSink + ?Sized> RendererSink for Arc<T> {
    fn apply(&self, patch: &ViewPatch) {
        (**self).apply(patch);
    }
}

impl<T: Clock + ?Sized> Clock for Arc<T> {
    fn now(&self) -> Timestamp {
        (**self).now()
    }
}

impl<T: Catalogue + ?Sized> Catalogue for Arc<T> {
    fn spec(&self, kind: &str) -> Option<&ComponentSpec> {
        (**self).spec(kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Zero;
    impl Clock for Zero {
        fn now(&self) -> Timestamp {
            Timestamp::from_secs(0)
        }
    }

    #[test]
    fn a_port_can_be_used_as_a_shared_trait_object() {
        let clock: Arc<dyn Clock> = Arc::new(Zero);
        assert_eq!(clock.now(), Timestamp::from_secs(0));
        // An `Arc<dyn Clock>` is itself a `Clock`, so it can be handed to a generic engine.
        fn takes(clock: impl Clock) -> Timestamp {
            clock.now()
        }
        assert_eq!(takes(clock), Timestamp::from_secs(0));
    }
}

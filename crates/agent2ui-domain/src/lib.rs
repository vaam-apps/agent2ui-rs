//! Pure types of agent2ui: the messages an agent sends and the view and patch protocol.
//!
//! This crate is the centre of the hexagon. It does no I/O, starts no async runtime and depends
//! on no other crate of the workspace. Everything else points at it.
//!
//! **Skeleton.** The error vocabulary is real. The protocol types below it (`Message`, `ViewPatch`,
//! `RendererMessage`, `Value`, the ids, `ComponentSpec`, `Timestamp`) are placeholders that fix the
//! names the ports use; they are fleshed out when the engine lands.

use std::time::Duration;

use thiserror::Error;

/// The identity of a surface. Placeholder: fleshed out when the engine lands.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SurfaceId(pub String);

/// The identity of a component within a surface. Placeholder: fleshed out when the engine lands.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ComponentId(pub String);

/// A value a person enters or a surface holds. Placeholder: fleshed out when the engine lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value(pub String);

/// A message from the agent. Placeholder: fleshed out when the engine lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message(pub String);

/// A resolved change of the view, for a renderer. Placeholder: fleshed out when the engine lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewPatch(pub String);

/// A message the core sends back toward the agent: an error or an action. Placeholder: fleshed out
/// when the engine lands.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RendererMessage {
    /// Something the core refused; it carries the class, never the refused value.
    Error(ErrorClass),
    /// An action a person took.
    Action {
        /// The surface of the component.
        surface: SurfaceId,
        /// The component the person pressed.
        component: ComponentId,
    },
}

/// The rules of one component kind. Placeholder: fleshed out when the engine lands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComponentSpec {
    /// The props the component must have.
    pub required_props: Vec<String>,
    /// The prop a person can edit, if any.
    pub editable_prop: Option<String>,
}

/// A point in time, as the time since the Unix epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(pub Duration);

/// The class of an error. Callers decide from the class, never from the variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorClass {
    /// The input is malformed or breaks a rule of the protocol; retrying it unchanged fails again.
    Invalid,
    /// The input is well formed but names something this build does not support.
    Unsupported,
    /// A dependency could not answer now; retrying later may succeed.
    Unavailable,
    /// A bug in agent2ui.
    Internal,
}

/// Anything that can say which [`ErrorClass`] it belongs to.
pub trait Classify {
    /// The class of this error.
    fn class(&self) -> ErrorClass;
}

/// An error of the domain.
#[derive(Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum DomainError {
    /// A message or value broke a rule of the protocol.
    #[error("invalid: {reason}")]
    Invalid {
        /// What rule was broken, without the offending value.
        reason: String,
    },
}

impl Classify for DomainError {
    fn class(&self) -> ErrorClass {
        match self {
            Self::Invalid { .. } => ErrorClass::Invalid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invalid_error_is_classed_invalid() {
        let error = DomainError::Invalid {
            reason: "empty id".into(),
        };
        assert_eq!(error.class(), ErrorClass::Invalid);
        assert_eq!(error.to_string(), "invalid: empty id");
    }
}

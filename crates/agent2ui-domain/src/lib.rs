//! Pure types of agent2ui: the messages an agent sends and the view and patch protocol.
//!
//! This crate is the centre of the hexagon. It does no I/O, starts no async runtime and depends
//! on no other crate of the workspace. Everything else points at it.
//!
//! **Skeleton.** Only the error vocabulary exists so far; the message and patch types land in
//! the next change.

use thiserror::Error;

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

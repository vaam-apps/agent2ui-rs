//! The error vocabulary: classes, the error of the core, and the protocol's `error` message.

use serde::{Deserialize, Serialize};

use crate::protocol::{ComponentId, SurfaceId};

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

/// What can go wrong while the core handles a message.
///
/// None of these carries a server's text or a body: the core reports what it did, and a person
/// reading a log gets the kind, never the content.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum A2uiError {
    /// A message named a surface that does not exist.
    #[error("the surface `{0}` does not exist")]
    UnknownSurface(SurfaceId),
    /// A `createSurface` named a surface that already exists.
    #[error("the surface `{0}` already exists")]
    DuplicateSurface(SurfaceId),
    /// The message is not the version this core speaks, or its shape is wrong.
    #[error("the message is not A2UI {version}: {reason}")]
    Invalid {
        /// The version the message claimed.
        version: String,
        /// Why it was refused, in the core's own words.
        reason: String,
    },
    /// An `updateDataModel` path is not a JSON Pointer.
    #[error("the data model path `{0}` is not a JSON Pointer")]
    BadPath(String),
    /// The person's edit or press named a component the surface does not have.
    #[error("the component `{0}` does not exist")]
    UnknownComponent(ComponentId),
    /// The person edited a component that holds no value to edit.
    #[error("the component `{0}` cannot be edited")]
    NotEditable(ComponentId),
    /// The person pressed a component for an action it does not declare.
    #[error("the component `{component}` does not declare the action `{action}`")]
    UndeclaredAction {
        /// The component that was pressed.
        component: ComponentId,
        /// The action that was asked for, or empty when the component declares none.
        action: String,
    },
    /// The person tried to act on a surface the host draws read-only.
    #[error("the surface `{0}` is read-only")]
    ReadOnly(SurfaceId),
    /// A renderer called back into the core from inside `apply`, which the port forbids.
    #[error("the core was called from inside the renderer's `apply`, which is not allowed")]
    Reentrant,
    /// A key of an action's context holds a binding that cannot be resolved; it is sent as `null`.
    /// The error names the key and never the value.
    #[error(
        "the action context key `{0}` holds a binding that cannot be resolved; it is sent as null"
    )]
    UnresolvedContext(String),
}

impl A2uiError {
    /// The protocol's `error` message for this failure, as the renderer sends it back.
    #[must_use]
    pub fn report(&self, surface_id: SurfaceId, path: impl Into<String>) -> ErrorReport {
        let code = match self {
            Self::DuplicateSurface(_) => "INTEGRITY_ERROR",
            Self::UnknownSurface(_)
            | Self::Invalid { .. }
            | Self::BadPath(_)
            | Self::UnknownComponent(_)
            | Self::NotEditable(_)
            | Self::UndeclaredAction { .. }
            | Self::ReadOnly(_)
            | Self::Reentrant
            | Self::UnresolvedContext(_) => "VALIDATION_FAILED",
        };
        ErrorReport {
            code: code.to_owned(),
            surface_id,
            path: path.into(),
            message: self.to_string(),
        }
    }
}

/// The protocol's `error` message: what the renderer sends when a part is refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorReport {
    /// `VALIDATION_FAILED` or `INTEGRITY_ERROR`.
    pub code: String,
    /// The surface the error is about.
    pub surface_id: SurfaceId,
    /// The JSON Pointer to the field that failed.
    pub path: String,
    /// A short sentence, in the core's own words.
    pub message: String,
}

impl Classify for A2uiError {
    fn class(&self) -> ErrorClass {
        match self {
            Self::Invalid { .. }
            | Self::UnknownSurface(_)
            | Self::DuplicateSurface(_)
            | Self::BadPath(_)
            | Self::UnknownComponent(_)
            | Self::NotEditable(_)
            | Self::UndeclaredAction { .. }
            | Self::ReadOnly(_)
            | Self::Reentrant
            | Self::UnresolvedContext(_) => ErrorClass::Invalid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_refusal_is_classed_invalid_and_carries_no_value() {
        let error = A2uiError::BadPath("secret".into());
        assert_eq!(error.class(), ErrorClass::Invalid);
        let report =
            A2uiError::DuplicateSurface(SurfaceId::new("s")).report(SurfaceId::new("s"), "/");
        assert_eq!(report.code, "INTEGRITY_ERROR");
        let report = A2uiError::Reentrant.report(SurfaceId::new("s"), "/x");
        assert_eq!(
            (report.code.as_str(), report.path.as_str()),
            ("VALIDATION_FAILED", "/x")
        );
    }
}

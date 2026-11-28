//! Pure types of agent2ui: the A2UI v1.0 messages an agent sends, the resolved view and patch
//! protocol a renderer draws from, and the error vocabulary.
//!
//! This crate is the centre of the hexagon. It does no I/O, starts no async runtime and depends
//! on no other crate of the workspace. Everything else points at it.
//!
//! | Module | Holds |
//! |---|---|
//! | [`protocol`] (re-exported at the root) | the envelope [`Message`], its [`Operation`]s, [`Surface`], [`Component`], [`DataModel`], and what goes back: [`RendererMessage`], [`UserAction`] |
//! | [`view`] | the resolved view: [`ViewPatch`], [`Node`], [`NodeStatus`], [`view::Value`], [`View`] |
//! | [`error`] | [`ErrorClass`], [`Classify`], [`A2uiError`], [`ErrorReport`] |
//! | [`spec`] | [`ComponentSpec`], the rules of one component kind |
//! | [`time`] | [`Timestamp`] |

pub mod error;
pub mod protocol;
pub mod spec;
pub mod time;
pub mod view;

pub use error::{A2uiError, Classify, ErrorClass, ErrorReport};
pub use protocol::{
    CatalogId, Component, ComponentId, CreateSurface, DataModel, DeleteSurface, Message, Operation,
    RendererMessage, Surface, SurfaceId, UpdateComponents, UpdateDataModel, UserAction, VERSION,
};
pub use spec::{Check, ComponentSpec};
pub use time::Timestamp;
pub use view::{Node, NodeStatus, View, ViewPatch};

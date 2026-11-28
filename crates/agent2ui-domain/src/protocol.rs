//! The A2UI v1.0 protocol: the surfaces an agent draws, and the messages that build them.
//!
//! The protocol is a stream of JSON envelopes from the agent to the renderer, and a stream of
//! `action` and `error` messages back. This module is the renderer's reading of it: the four
//! concepts [`Surface`], [`Component`], [`DataModel`] and [`UserAction`], and the messages around
//! them. It is pure: no transport, no UI toolkit, no catalogue.
//!
//! v1.0 renames the two sides to agent and renderer, prefixes dynamic bindings with `@` (`@path`,
//! `@call`) and the component envelope mixins with `@` (`@catalogId`, `@accessibility`,
//! `@metadata`, `@checks`), lets `createSurface` carry components and a data model inline, makes
//! `updateDataModel.value` required (`null` deletes), and drops `theme`. The function-call
//! messages (`callRendererFunction`, `agentFunctionResponse`) are deferred and are not part of
//! this crate yet.
//!
//! The catalogue is the renderer's, so a [`Component`]'s properties are an open JSON map: the core
//! accepts a component it does not know and lets the renderer show a safe fallback.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{A2uiError, ErrorReport};

/// The A2UI protocol version this core speaks.
pub const VERSION: &str = "1.0";

/// A surface's id: unique for the renderer's lifetime.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SurfaceId(String);

impl SurfaceId {
    /// Wraps an id. The core checks it is not empty when a surface is created.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The id as the wire carries it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SurfaceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for SurfaceId {
    fn from(id: &str) -> Self {
        Self(id.to_owned())
    }
}

impl From<String> for SurfaceId {
    fn from(id: String) -> Self {
        Self(id)
    }
}

/// A component's id: unique within its surface.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ComponentId(String);

impl ComponentId {
    /// Wraps an id.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The id as the wire carries it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ComponentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for ComponentId {
    fn from(id: &str) -> Self {
        Self(id.to_owned())
    }
}

impl From<String> for ComponentId {
    fn from(id: String) -> Self {
        Self(id)
    }
}

/// A catalogue's id: a string the renderer and the agent agree on, not a URL to fetch.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CatalogId(String);

impl CatalogId {
    /// Wraps an id.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The id as the wire carries it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CatalogId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for CatalogId {
    fn from(id: &str) -> Self {
        Self(id.to_owned())
    }
}

impl From<String> for CatalogId {
    fn from(id: String) -> Self {
        Self(id)
    }
}

/// One element of a surface: an id, a component kind, and its properties.
///
/// The properties are an open JSON map because the catalogue is the renderer's: the core checks the
/// protocol's structure, never the catalogue's. A component the renderer does not know is the
/// renderer's to fall back on. The `@`-prefixed fields are v1.0's component envelope mixins; a
/// catalogue component may still declare its own bare `catalogId`, `accessibility`, `metadata` or
/// `checks` property, which stays in [`Component::properties`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Component {
    /// The component's id, unique within its surface.
    pub id: ComponentId,
    /// The component kind, as the catalogue names it (`Text`, `Button`, …).
    #[serde(rename = "component")]
    pub kind: String,
    /// The catalogue this component comes from, overriding the surface's default.
    #[serde(
        rename = "@catalogId",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub catalog_id: Option<CatalogId>,
    /// Accessibility attributes (`label`, `description`, `live`, `hidden`).
    #[serde(
        rename = "@accessibility",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub accessibility: Option<Value>,
    /// Component-level metadata.
    #[serde(rename = "@metadata", default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Value>,
    /// Validation rules the renderer evaluates.
    #[serde(rename = "@checks", default, skip_serializing_if = "Option::is_none")]
    pub checks: Option<Value>,
    /// Everything else the component carries, kept as the wire sent it.
    #[serde(flatten)]
    pub properties: Map<String, Value>,
}

impl Component {
    /// A component with no properties.
    #[must_use]
    pub fn new(id: impl Into<ComponentId>, kind: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind: kind.into(),
            catalog_id: None,
            accessibility: None,
            metadata: None,
            checks: None,
            properties: Map::new(),
        }
    }
}

/// A surface's data model: the values its components bind to, as JSON.
///
/// The protocol updates it by JSON Pointer, with upsert semantics: a path that exists is updated,
/// one that does not is created, and a `null` value removes the key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DataModel(Value);

impl Default for DataModel {
    fn default() -> Self {
        Self(Value::Object(Map::new()))
    }
}

impl DataModel {
    /// An empty data model.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A data model from a JSON value.
    #[must_use]
    pub fn from_value(value: Value) -> Self {
        Self(value)
    }

    /// The data model as JSON.
    #[must_use]
    pub fn value(&self) -> &Value {
        &self.0
    }

    /// The value at a JSON Pointer, or `None` when the path leads nowhere. `""` and `/` are the
    /// whole model.
    #[must_use]
    pub fn get(&self, path: &str) -> Option<&Value> {
        if path.is_empty() || path == "/" {
            Some(&self.0)
        } else {
            self.0.pointer(path)
        }
    }

    /// Applies one `updateDataModel`: upserts `value` at `path`, or removes the key when `value`
    /// is `null`. A missing or `/` path replaces the whole model.
    ///
    /// A token walks into an object by key and into a list by index; a list keeps its other items
    /// (`/items/0/label` changes one label). An index one past the end (or `-`) appends. A
    /// `null` at a list index leaves a `null` there, so the other indexes do not move. A scalar
    /// or a missing key on the way is replaced by an object, as the protocol upserts.
    ///
    /// # Errors
    /// [`A2uiError::BadPath`] when `path` is not a JSON Pointer, or an index is out of range.
    pub fn apply(&mut self, path: Option<&str>, value: Value) -> Result<(), A2uiError> {
        let path = path.unwrap_or("/");
        if path.is_empty() || path == "/" {
            self.0 = value;
            return Ok(());
        }
        let tokens = pointer_tokens(path)?;
        let (last, parents) = tokens
            .split_last()
            .ok_or_else(|| A2uiError::BadPath(path.to_owned()))?;
        let mut current = &mut self.0;
        for token in parents {
            current = step_into(current, token, path)?;
        }
        set_child(current, last, value, path)
    }
}

/// The child of `current` at `token`, made an object entry when `current` is not a list.
fn step_into<'a>(
    current: &'a mut Value,
    token: &str,
    path: &str,
) -> Result<&'a mut Value, A2uiError> {
    let bad = || A2uiError::BadPath(path.to_owned());
    if current.is_array() {
        let index = token.parse::<usize>().map_err(|_| bad())?;
        return current
            .as_array_mut()
            .and_then(|items| items.get_mut(index))
            .ok_or_else(bad);
    }
    if !current.is_object() {
        *current = Value::Object(Map::new());
    }
    let Value::Object(map) = current else {
        return Err(bad());
    };
    Ok(map
        .entry(token.to_owned())
        .or_insert_with(|| Value::Object(Map::new())))
}

/// Upserts (or, for `null`, removes) the child of `current` at `token`.
fn set_child(current: &mut Value, token: &str, value: Value, path: &str) -> Result<(), A2uiError> {
    let bad = || A2uiError::BadPath(path.to_owned());
    if let Value::Array(items) = current {
        let index = if token == "-" {
            items.len()
        } else {
            token.parse::<usize>().map_err(|_| bad())?
        };
        if let Some(slot) = items.get_mut(index) {
            *slot = value;
            return Ok(());
        }
        if index == items.len() && !value.is_null() {
            items.push(value);
            return Ok(());
        }
        return Err(bad());
    }
    if !current.is_object() {
        *current = Value::Object(Map::new());
    }
    let Value::Object(map) = current else {
        return Err(bad());
    };
    if value.is_null() {
        map.remove(token);
    } else {
        map.insert(token.to_owned(), value);
    }
    Ok(())
}

/// Splits a JSON Pointer into its unescaped tokens (`~1` is `/`, `~0` is `~`).
fn pointer_tokens(path: &str) -> Result<Vec<String>, A2uiError> {
    let Some(rest) = path.strip_prefix('/') else {
        return Err(A2uiError::BadPath(path.to_owned()));
    };
    Ok(rest
        .split('/')
        .map(|token| token.replace("~1", "/").replace("~0", "~"))
        .collect())
}

/// `skip_serializing_if` for a `false` flag: the protocol's default is omitted.
#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if takes a reference"
)]
fn is_false(value: &bool) -> bool {
    !*value
}

/// A UI area an agent created: its id, its catalogue, its components and its data model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Surface {
    /// The surface's id.
    pub id: SurfaceId,
    /// The default catalogue for the surface, if the agent named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<CatalogId>,
    /// Whether the renderer sends the whole data model with every action.
    #[serde(default)]
    pub send_data_model: bool,
    /// Surface-level metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Value>,
    /// The components, by id. The tree is the renderer's to build from the id references.
    pub components: BTreeMap<ComponentId, Component>,
    /// The values the components bind to.
    pub data_model: DataModel,
}

impl Surface {
    /// A new, empty surface.
    #[must_use]
    pub fn new(id: impl Into<SurfaceId>, catalog_id: Option<CatalogId>) -> Self {
        Self {
            id: id.into(),
            catalog_id,
            send_data_model: false,
            metadata: None,
            components: BTreeMap::new(),
            data_model: DataModel::new(),
        }
    }

    /// Adds or replaces components, as `updateComponents` does.
    pub fn upsert_components(&mut self, components: impl IntoIterator<Item = Component>) {
        for component in components {
            self.components.insert(component.id.clone(), component);
        }
    }
}

/// A person's interaction with a surface, as the renderer sends it back to the agent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserAction {
    /// The action's name, from the component's `action`.
    pub name: String,
    /// The surface the action came from.
    pub surface_id: SurfaceId,
    /// The component that triggered it.
    pub source_component_id: ComponentId,
    /// An ISO 8601 timestamp.
    pub timestamp: String,
    /// The context the component's `action` carried.
    #[serde(default)]
    pub context: Value,
    /// The agent-authored line the renderer resolved from `Action.event.userMessage`, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_message: Option<String>,
    /// Action-level metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Value>,
}

/// What the renderer sends back to the agent: an `action`, or an `error`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RendererMessage {
    /// A person's interaction.
    Action(UserAction),
    /// A part the renderer refused.
    Error(ErrorReport),
}

/// The four agent-to-renderer operations, as the envelope's key names them.
///
/// v1.0 also defines `callRendererFunction` and `agentFunctionResponse`; they are deferred
/// and are not part of this core yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Operation {
    /// Creates a surface.
    CreateSurface(CreateSurface),
    /// Adds or updates a surface's components.
    UpdateComponents(UpdateComponents),
    /// Updates a surface's data model.
    UpdateDataModel(UpdateDataModel),
    /// Removes a surface.
    DeleteSurface(DeleteSurface),
}

/// `createSurface`: the surface's id, its optional catalogue, and optionally its first components
/// and data model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSurface {
    /// The surface's id.
    pub surface_id: SurfaceId,
    /// The default catalogue for the surface, if the agent named one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<CatalogId>,
    /// Whether the renderer sends the whole data model with every action.
    #[serde(default, skip_serializing_if = "is_false")]
    pub send_data_model: bool,
    /// The first components, so a whole UI can arrive in one message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components: Option<Vec<Component>>,
    /// The initial data model, applied before the components resolve.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_model: Option<Value>,
    /// Surface-level metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Value>,
}

/// `updateComponents`: the components to add or replace.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateComponents {
    /// The surface to update.
    pub surface_id: SurfaceId,
    /// The components, as a flat adjacency list.
    pub components: Vec<Component>,
}

/// `updateDataModel`: the value to upsert at a JSON Pointer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDataModel {
    /// The surface to update.
    pub surface_id: SurfaceId,
    /// The JSON Pointer to update. Missing or `/` replaces the whole model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The new value. Required in v1.0; `null` removes the key at `path`.
    pub value: Value,
}

/// `deleteSurface`: the surface to remove.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSurface {
    /// The surface to remove.
    pub surface_id: SurfaceId,
}

/// One A2UI envelope: the version, and exactly one operation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// The protocol version, `1.0`.
    pub version: String,
    /// The operation the envelope carries.
    #[serde(flatten)]
    pub operation: Operation,
}

impl Message {
    /// An envelope for `operation`, at this core's version.
    #[must_use]
    pub fn new(operation: Operation) -> Self {
        Self {
            version: VERSION.to_owned(),
            operation,
        }
    }

    /// The surface this message is about.
    #[must_use]
    pub fn surface_id(&self) -> &SurfaceId {
        match &self.operation {
            Operation::CreateSurface(message) => &message.surface_id,
            Operation::UpdateComponents(message) => &message.surface_id,
            Operation::UpdateDataModel(message) => &message.surface_id,
            Operation::DeleteSurface(message) => &message.surface_id,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, reason = "a test that cannot set up should panic")]

    use super::*;

    #[test]
    fn an_envelope_round_trips_through_its_wire_shape() {
        let json = r#"{"version":"1.0","createSurface":{"surfaceId":"s","catalogId":"c"}}"#;
        let message: Message = serde_json::from_str(json).expect("a v1.0 envelope");
        assert_eq!(message.version, VERSION);
        assert_eq!(
            message.operation,
            Operation::CreateSurface(CreateSurface {
                surface_id: SurfaceId::new("s"),
                catalog_id: Some(CatalogId::new("c")),
                send_data_model: false,
                components: None,
                data_model: None,
                metadata: None,
            })
        );
        assert_eq!(serde_json::to_string(&message).expect("back"), json);
    }

    #[test]
    fn a_component_keeps_the_properties_the_catalogue_owns() {
        let json = r#"{"id":"root","component":"Column","children":["a"],"weight":1}"#;
        let component: Component = serde_json::from_str(json).expect("a component");
        assert_eq!(component.id, ComponentId::new("root"));
        assert_eq!(component.kind, "Column");
        assert_eq!(component.properties["weight"], Value::from(1));
        assert_eq!(serde_json::to_string(&component).expect("back"), json);
    }

    #[test]
    fn a_component_reads_the_v1_0_envelope_mixins() {
        let json = r#"{"id":"email","component":"TextField","@catalogId":"c","@checks":[{"condition":{"@call":"required"}}],"value":{"@path":"/email"}}"#;
        let component: Component = serde_json::from_str(json).expect("a component");
        assert_eq!(component.catalog_id, Some(CatalogId::new("c")));
        assert!(component.checks.is_some());
        assert_eq!(
            component.properties["value"]["@path"],
            Value::from("/email")
        );
        assert_eq!(serde_json::to_string(&component).expect("back"), json);
    }

    #[test]
    fn a_catalogue_component_keeps_its_own_bare_metadata() {
        // v1.0: a catalogue component may declare its own `metadata`; only `@metadata` is the
        // envelope mixin.
        let json = r#"{"id":"table","component":"Table","metadata":{"page":1},"@metadata":{"extensions":{}}}"#;
        let component: Component = serde_json::from_str(json).expect("a component");
        assert_eq!(component.properties["metadata"]["page"], Value::from(1));
        assert!(component.metadata.is_some());
        let back: Component =
            serde_json::from_str(&serde_json::to_string(&component).expect("back")).expect("back");
        assert_eq!(back, component);
    }

    #[test]
    fn the_data_model_upserts_and_removes_by_pointer() {
        let mut model = DataModel::new();
        model
            .apply(Some("/contact/firstName"), Value::from("John"))
            .expect("upsert");
        model
            .apply(Some("/contact/lastName"), Value::from("Doe"))
            .expect("upsert");
        assert_eq!(model.value()["contact"]["firstName"], Value::from("John"));
        model
            .apply(Some("/contact/lastName"), Value::Null)
            .expect("remove");
        assert!(model.value()["contact"].get("lastName").is_none());
        model
            .apply(None, serde_json::json!({"a": 1}))
            .expect("replace");
        assert_eq!(model.value(), &serde_json::json!({"a": 1}));
    }

    #[test]
    fn an_update_inside_a_list_keeps_the_rest_of_the_list() {
        let mut model = DataModel::from_value(serde_json::json!({
            "items": [{"label": "a", "n": 1}, {"label": "b"}]
        }));
        model
            .apply(Some("/items/0/label"), Value::from("changed"))
            .expect("a label inside a list");
        assert_eq!(
            model.value(),
            &serde_json::json!({"items": [{"label": "changed", "n": 1}, {"label": "b"}]})
        );
        model
            .apply(Some("/items/-"), serde_json::json!({"label": "c"}))
            .expect("append");
        model
            .apply(Some("/items/1"), Value::Null)
            .expect("null at an index leaves a null");
        assert_eq!(
            model.value()["items"],
            serde_json::json!([{"label": "changed", "n": 1}, null, {"label": "c"}])
        );
        assert_eq!(
            model.get("/items/2/label"),
            Some(&Value::from("c")),
            "a pointer reads through a list"
        );
        assert!(
            model
                .apply(Some("/items/9/label"), Value::from("x"))
                .is_err()
        );
        assert!(model.apply(Some("/items/x"), Value::from("x")).is_err());
    }

    #[test]
    fn a_pointer_reads_escapes_and_a_missing_path_is_none() {
        let model = DataModel::from_value(serde_json::json!({"a/b": {"~c": 1}}));
        assert_eq!(model.get("/a~1b/~0c"), Some(&Value::from(1)));
        assert_eq!(model.get("/missing"), None);
        assert_eq!(model.get("/"), Some(model.value()));
    }

    #[test]
    fn a_relative_path_is_not_a_pointer() {
        let mut model = DataModel::new();
        assert_eq!(
            model.apply(Some("contact"), Value::from(1)),
            Err(A2uiError::BadPath("contact".to_owned()))
        );
    }
}

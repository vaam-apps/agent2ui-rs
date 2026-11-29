//! The A2UI fakes and the conformance suite of golden v1.0 message sequences.
//!
//! [`FakeRenderer`] is the outbound port's fake: it folds every patch the core hands it into a
//! [`View`] per surface, so a test can observe what the core would draw. [`MemoryInbound`] is the
//! inbound port's fake: a deliberately naive core, in memory, with no I/O. It does not resolve a
//! binding or diff (every patch is the whole surface); it exists to prove the ports can be
//! implemented and to give the suite something that passes. The suite, [`run_conformance`], drives
//! a core with the golden sequences in `fixtures/v1_0/` and checks what the renderer holds;
//! the real core, in `agent2ui_core`, passes it too, and its own tests check what the suite cannot
//! see in a naive core: the resolved values and the minimal patches.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use agent2ui_domain::view::{Node, NodeStatus, Value, View, ViewPatch};
use agent2ui_domain::{
    A2uiError, Component, ComponentId, DataModel, Message, Operation, RendererMessage, Surface,
    SurfaceId, UserAction, VERSION,
};
use agent2ui_ports::{Inbound, RendererSink};

use crate::FixedClock;

/// One call the core made to the renderer, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenderCall {
    /// A patch with this revision was applied to the surface.
    Applied(SurfaceId, u64),
    /// The surface was deleted, by a patch with this revision.
    Deleted(SurfaceId, u64),
}

/// The outbound port's fake: it folds the patches into a [`View`] per surface and records each
/// call and each patch, in order.
#[derive(Debug, Default)]
pub struct FakeRenderer {
    views: Mutex<BTreeMap<SurfaceId, View>>,
    calls: Mutex<Vec<RenderCall>>,
    patches: Mutex<Vec<ViewPatch>>,
}

impl FakeRenderer {
    /// An empty fake.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The views the core has drawn, by surface id.
    #[must_use]
    pub fn views(&self) -> BTreeMap<SurfaceId, View> {
        self.views
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// One surface's view, if the core has drawn it and not deleted it.
    #[must_use]
    pub fn view(&self, id: &SurfaceId) -> Option<View> {
        self.views
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .cloned()
    }

    /// Every call the core made, in order.
    #[must_use]
    pub fn calls(&self) -> Vec<RenderCall> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Every patch the core made, in order.
    #[must_use]
    pub fn patches(&self) -> Vec<ViewPatch> {
        self.patches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl RendererSink for FakeRenderer {
    fn apply(&self, patch: &ViewPatch) {
        self.patches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(patch.clone());
        let mut views = self.views.lock().unwrap_or_else(PoisonError::into_inner);
        let call = if patch.deleted {
            views.remove(&patch.surface_id);
            RenderCall::Deleted(patch.surface_id.clone(), patch.revision)
        } else {
            views
                .entry(patch.surface_id.clone())
                .or_default()
                .apply(patch);
            RenderCall::Applied(patch.surface_id.clone(), patch.revision)
        };
        drop(views);
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(call);
    }
}

/// The ids a component names as its children: `children`, then the single `child`.
fn child_ids(component: &Component) -> Vec<ComponentId> {
    let mut ids = Vec::new();
    if let Some(serde_json::Value::Array(list)) = component.properties.get("children") {
        ids.extend(
            list.iter()
                .filter_map(|id| id.as_str())
                .map(ComponentId::from),
        );
    }
    if let Some(serde_json::Value::String(id)) = component.properties.get("child") {
        ids.push(ComponentId::from(id.as_str()));
    }
    ids
}

/// The naive view of a component: every property as it came, no binding resolved, nothing checked.
fn naive_node(component: &Component) -> Node {
    Node {
        id: component.id.clone(),
        kind: component.kind.clone(),
        status: NodeStatus::Ok,
        props: component
            .properties
            .iter()
            .filter(|(key, _)| !matches!(key.as_str(), "children" | "child" | "action"))
            .map(|(key, value)| (key.clone(), Value::from_json(value)))
            .collect(),
        child_ids: child_ids(component),
    }
}

/// The inbound port's fake: a naive core, in memory, with no I/O.
///
/// It keeps the surfaces, applies the protocol's rules, and tells the renderer the whole surface
/// after every change. It resolves nothing and checks no component, so it is no model for the real
/// core's views; the real core must pass the same suite.
pub struct MemoryInbound {
    renderer: Arc<dyn RendererSink>,
    state: Mutex<MemoryState>,
}

#[derive(Default)]
struct MemoryState {
    surfaces: BTreeMap<SurfaceId, Surface>,
    revisions: BTreeMap<SurfaceId, u64>,
}

impl MemoryInbound {
    /// A core that draws through `renderer`.
    #[must_use]
    pub fn new(renderer: Arc<dyn RendererSink>) -> Self {
        Self {
            renderer,
            state: Mutex::new(MemoryState::default()),
        }
    }

    /// The surfaces the core holds, by id.
    #[must_use]
    pub fn surfaces(&self) -> BTreeMap<SurfaceId, Surface> {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .surfaces
            .clone()
    }

    /// Hands the renderer the whole surface (or its deletion), with the next revision.
    fn emit(&self, state: &mut MemoryState, id: &SurfaceId, deleted: bool) {
        let revision = {
            let counter = state.revisions.entry(id.clone()).or_insert(0);
            *counter += 1;
            *counter
        };
        let (upserted, root_id) = match state.surfaces.get(id) {
            Some(surface) if !deleted => (
                surface.components.values().map(naive_node).collect(),
                surface
                    .components
                    .contains_key(&ComponentId::new("root"))
                    .then(|| ComponentId::new("root")),
            ),
            _ => (Vec::new(), None),
        };
        self.renderer.apply(&ViewPatch {
            surface_id: id.clone(),
            revision,
            upserted,
            removed: Vec::new(),
            root_id,
            read_only: false,
            deleted,
        });
    }
}

/// The renderer's `error` message for a refused part.
fn refuse(error: &A2uiError, surface_id: &SurfaceId, path: &str) -> Vec<RendererMessage> {
    vec![RendererMessage::Error(
        error.report(surface_id.clone(), path),
    )]
}

/// The action a component declares: its `action.event`, or the catalogue's `actionId`.
fn declared_action(component: &Component) -> Option<(String, serde_json::Value)> {
    let event = component
        .properties
        .get("action")
        .and_then(|action| action.get("event"));
    if let Some(name) = event
        .and_then(|event| event.get("name"))
        .and_then(|name| name.as_str())
    {
        let context = event
            .and_then(|event| event.get("context"))
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        return Some((name.to_owned(), context));
    }
    component
        .properties
        .get("actionId")
        .and_then(|id| id.as_str())
        .map(|id| (id.to_owned(), serde_json::Value::Null))
}

impl Inbound for MemoryInbound {
    fn receive(&self, message: &Message) -> Vec<RendererMessage> {
        if message.version != VERSION {
            let error = A2uiError::Invalid {
                version: message.version.clone(),
                reason: format!("this core speaks {VERSION}"),
            };
            return refuse(&error, message.surface_id(), "/");
        }
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match &message.operation {
            Operation::CreateSurface(create) => {
                if state.surfaces.contains_key(&create.surface_id) {
                    let error = A2uiError::DuplicateSurface(create.surface_id.clone());
                    return refuse(&error, &create.surface_id, "/");
                }
                let mut surface =
                    Surface::new(create.surface_id.clone(), create.catalog_id.clone());
                surface.send_data_model = create.send_data_model;
                surface.metadata.clone_from(&create.metadata);
                // v1.0: the data model is applied first, so components bind against it.
                if let Some(data_model) = &create.data_model {
                    surface.data_model = DataModel::from_value(data_model.clone());
                }
                if let Some(components) = &create.components {
                    surface.upsert_components(components.iter().cloned());
                }
                state.surfaces.insert(create.surface_id.clone(), surface);
                self.emit(&mut state, &create.surface_id, false);
                Vec::new()
            }
            Operation::UpdateComponents(update) => {
                let Some(surface) = state.surfaces.get_mut(&update.surface_id) else {
                    let error = A2uiError::UnknownSurface(update.surface_id.clone());
                    return refuse(&error, &update.surface_id, "/");
                };
                surface.upsert_components(update.components.iter().cloned());
                self.emit(&mut state, &update.surface_id, false);
                Vec::new()
            }
            Operation::UpdateDataModel(update) => {
                let Some(surface) = state.surfaces.get_mut(&update.surface_id) else {
                    let error = A2uiError::UnknownSurface(update.surface_id.clone());
                    return refuse(&error, &update.surface_id, "/");
                };
                if let Err(error) = surface
                    .data_model
                    .apply(update.path.as_deref(), update.value.clone())
                {
                    let path = update.path.clone().unwrap_or_default();
                    return refuse(&error, &update.surface_id, &path);
                }
                self.emit(&mut state, &update.surface_id, false);
                Vec::new()
            }
            Operation::DeleteSurface(delete) => {
                if state.surfaces.remove(&delete.surface_id).is_none() {
                    let error = A2uiError::UnknownSurface(delete.surface_id.clone());
                    return refuse(&error, &delete.surface_id, "/");
                }
                self.emit(&mut state, &delete.surface_id, true);
                Vec::new()
            }
        }
    }

    fn edit_input(
        &self,
        surface_id: &SurfaceId,
        component_id: &ComponentId,
        _value: Value,
    ) -> Vec<RendererMessage> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(surface) = state.surfaces.get(surface_id) else {
            return refuse(
                &A2uiError::UnknownSurface(surface_id.clone()),
                surface_id,
                "/",
            );
        };
        if !surface.components.contains_key(component_id) {
            let error = A2uiError::UnknownComponent(component_id.clone());
            return refuse(&error, surface_id, &format!("/components/{component_id}"));
        }
        Vec::new()
    }

    fn submit_action(
        &self,
        surface_id: &SurfaceId,
        component_id: &ComponentId,
        action: Option<&str>,
    ) -> Vec<RendererMessage> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(surface) = state.surfaces.get(surface_id) else {
            return refuse(
                &A2uiError::UnknownSurface(surface_id.clone()),
                surface_id,
                "/",
            );
        };
        let path = format!("/components/{component_id}");
        let Some(component) = surface.components.get(component_id) else {
            let error = A2uiError::UnknownComponent(component_id.clone());
            return refuse(&error, surface_id, &path);
        };
        let declared = declared_action(component);
        let Some((name, context)) = declared.filter(|(name, _)| action.is_none_or(|a| a == name))
        else {
            let error = A2uiError::UndeclaredAction {
                component: component_id.clone(),
                action: action.unwrap_or_default().to_owned(),
            };
            return refuse(&error, surface_id, &path);
        };
        vec![RendererMessage::Action(UserAction {
            name,
            surface_id: surface_id.clone(),
            source_component_id: component_id.clone(),
            timestamp: FixedClock::SUITE.to_iso8601(),
            context,
            user_message: None,
            metadata: None,
        })]
    }
}

/// The golden sequences and the files expected of them, in `fixtures/v1_0/`.
pub mod golden {
    use agent2ui_domain::Message;

    /// The folder of the golden message sequences.
    pub const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/v1_0");

    /// The sequences that have an `expected/<name>.surfaces.json` and an `expected/<name>.view.json`.
    pub const WITH_VIEWS: [&str; 6] = [
        "port_report",
        "unknown_component",
        "malformed",
        "venues",
        "cycle",
        "earlier_version",
    ];

    /// Reads a fixture file under [`DIR`].
    ///
    /// # Panics
    /// When the file is missing or is not JSON: a fixture the suite cannot read is a bug in the suite.
    #[must_use]
    #[allow(
        clippy::expect_used,
        reason = "the suite's own fixtures: a failure is a bug in the suite"
    )]
    pub fn json(path: &str) -> serde_json::Value {
        let text = std::fs::read_to_string(format!("{DIR}/{path}")).expect("a fixture file");
        serde_json::from_str(&text).expect("a fixture that is JSON")
    }

    /// The messages of the golden sequence `name`.
    ///
    /// # Panics
    /// When the sequence is missing or does not parse.
    #[must_use]
    #[allow(
        clippy::expect_used,
        reason = "the suite's own fixtures: a failure is a bug in the suite"
    )]
    pub fn messages(name: &str) -> Vec<Message> {
        serde_json::from_value(json(&format!("{name}.json"))).expect("v1.0 messages")
    }
}

/// One golden case: a message sequence, and what the renderer must hold afterwards.
#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    messages: &'static str,
    check: fn(&FakeRenderer) -> Result<(), String>,
}

/// The view of surface `id`, or why there is none.
fn view_of(renderer: &FakeRenderer, id: &str) -> Result<View, String> {
    renderer
        .view(&SurfaceId::new(id))
        .ok_or_else(|| format!("the surface {id} exists"))
}

/// The surface `id` exists and holds `count` nodes.
fn holds(renderer: &FakeRenderer, id: &str, count: usize) -> Result<(), String> {
    let view = view_of(renderer, id)?;
    expect(
        view.nodes.len() == count,
        &format!("{id} holds {count} nodes"),
    )
}

/// The golden v1.0 message sequences, from the specification's examples and the app catalogue's.
fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "the specification's contact form",
            messages: include_str!("../fixtures/v1_0/contact_form.json"),
            check: |renderer| {
                let view = view_of(renderer, "contact_form_1")?;
                expect(
                    view.nodes.len() == 25,
                    "the surface holds the 25 components of the example",
                )?;
                expect(
                    view.root_id == Some(ComponentId::new("root")),
                    "the surface is mounted at the root",
                )?;
                expect(
                    view.nodes[&ComponentId::new("root")].kind == "Card",
                    "the root is a Card",
                )?;
                expect(
                    view.nodes[&ComponentId::new("submit_button")].kind == "Button",
                    "the submit button is a Button",
                )?;
                Ok(())
            },
        },
        Case {
            name: "a surface's lifecycle",
            messages: include_str!("../fixtures/v1_0/surface_lifecycle.json"),
            check: |renderer| {
                expect(renderer.views().is_empty(), "the deleted surface is gone")?;
                let id = SurfaceId::new("lifecycle");
                expect(
                    renderer.calls()
                        == vec![
                            RenderCall::Applied(id.clone(), 1),
                            RenderCall::Applied(id.clone(), 2),
                            RenderCall::Deleted(id, 3),
                        ],
                    "the renderer saw create, update and delete, in order, one revision each",
                )?;
                Ok(())
            },
        },
        Case {
            name: "the data model's upsert and remove",
            messages: include_str!("../fixtures/v1_0/data_model.json"),
            check: |renderer| holds(renderer, "model", 0),
        },
    ]
}

/// The standard catalogue's own sequences: the same protocol, its component names (`text`, `card`, ...).
fn catalogue_cases() -> Vec<Case> {
    vec![
        Case {
            name: "the standard catalogue's port report",
            messages: include_str!("../fixtures/v1_0/port_report.json"),
            check: |renderer| holds(renderer, "port_report", 16),
        },
        Case {
            name: "a component the catalogue does not name",
            messages: include_str!("../fixtures/v1_0/unknown_component.json"),
            check: |renderer| holds(renderer, "unknown", 3),
        },
        Case {
            name: "a component whose properties do not fit its kind",
            messages: include_str!("../fixtures/v1_0/malformed.json"),
            check: |renderer| holds(renderer, "malformed", 2),
        },
        Case {
            name: "a component tree that loops back on itself",
            messages: include_str!("../fixtures/v1_0/cycle.json"),
            check: |renderer| holds(renderer, "cycle", 2),
        },
        Case {
            name: "content made by an earlier agent version",
            messages: include_str!("../fixtures/v1_0/earlier_version.json"),
            check: |renderer| holds(renderer, "earlier", 3),
        },
        Case {
            name: "a surface the host will draw read-only",
            messages: include_str!("../fixtures/v1_0/venues.json"),
            check: |renderer| holds(renderer, "venues", 3),
        },
    ]
}

/// Runs the golden sequences against a core built by `make`, and returns the failures.
///
/// `make` is handed the [`FakeRenderer`] the core must draw through. The suite is the contract
/// between the core and its transports: a port's suite changes with the port, in the same pull
/// request.
///
/// # Errors
/// A string naming every case that failed, and why.
pub fn run_conformance(
    make: impl Fn(Arc<dyn RendererSink>) -> Arc<dyn Inbound>,
) -> Result<(), String> {
    let mut failures = Vec::new();
    // Every golden sequence runs twice: by reference and by value. `receive_owned` must leave the
    // renderer holding exactly what `receive` does.
    for (case, owned) in cases()
        .into_iter()
        .chain(catalogue_cases())
        .flat_map(|case| [(case, false), (case, true)])
    {
        let label = if owned {
            format!("{} (owned)", case.name)
        } else {
            case.name.to_owned()
        };
        let renderer = Arc::new(FakeRenderer::new());
        let core = make(Arc::clone(&renderer) as Arc<dyn RendererSink>);
        let messages: Vec<Message> = match serde_json::from_str(case.messages) {
            Ok(messages) => messages,
            Err(error) => {
                failures.push(format!("{}: the fixture does not parse: {error}", label));
                continue;
            }
        };
        let mut sent = Vec::new();
        if owned {
            sent.extend(core.receive_all_owned(messages));
        } else {
            for message in &messages {
                sent.extend(core.receive(message));
            }
        }
        if let Err(why) = (case.check)(&renderer) {
            failures.push(format!("{}: {why}", label));
        }
        if !sent.is_empty() {
            failures.push(format!(
                "{}: the core sent {} message(s) for a valid sequence",
                label,
                sent.len()
            ));
        }
        if !revisions_grow(&renderer.patches()) {
            failures.push(format!(
                "{}: a surface's patch revisions must grow, one by one",
                label
            ));
        }
    }
    failures.extend(action_cases(&make));
    failures.extend(refusal_cases(&make));
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

/// Each surface's patches are numbered 1, 2, 3, ... with no gap and no repeat.
fn revisions_grow(patches: &[ViewPatch]) -> bool {
    let mut last: BTreeMap<&SurfaceId, u64> = BTreeMap::new();
    patches.iter().all(|patch| {
        let counter = last.entry(&patch.surface_id).or_insert(0);
        *counter += 1;
        patch.revision == *counter
    })
}

/// The messages a test sends to set a surface up.
#[allow(
    clippy::expect_used,
    reason = "the suite's own fixtures are literals: a parse failure is a bug in the suite"
)]
fn message(json: &str) -> Message {
    serde_json::from_str(json).expect("a v1.0 envelope")
}

/// The person's side: an edit and a press come back as the renderer's `action`, built by the core.
fn action_cases(make: &impl Fn(Arc<dyn RendererSink>) -> Arc<dyn Inbound>) -> Vec<String> {
    let mut failures = Vec::new();
    let renderer = Arc::new(FakeRenderer::new());
    let core = make(Arc::clone(&renderer) as Arc<dyn RendererSink>);
    let _ = core.receive(&message(
        r#"{"version":"1.0","createSurface":{"surfaceId":"form","catalogId":"c"}}"#,
    ));
    let _ = core.receive(&message(
        r#"{"version":"1.0","updateComponents":{"surfaceId":"form","components":[
            {"id":"root","component":"card","title":"Form","children":["name","submit_button"]},
            {"id":"name","component":"input","label":"Name","value":"Ada"},
            {"id":"submit_button","component":"button","label":"Send",
             "action":{"event":{"name":"submitContactForm","context":{"formId":"form"}}}}
        ]}}"#,
    ));
    let (form, button) = (SurfaceId::new("form"), ComponentId::new("submit_button"));

    let expected = vec![RendererMessage::Action(UserAction {
        name: "submitContactForm".to_owned(),
        surface_id: form.clone(),
        source_component_id: button.clone(),
        timestamp: String::new(),
        context: serde_json::json!({"formId": "form"}),
        user_message: None,
        metadata: None,
    })];
    for asked in [None, Some("submitContactForm")] {
        let mut sent = core.submit_action(&form, &button, asked);
        for message in &mut sent {
            if let RendererMessage::Action(action) = message {
                action.timestamp.clear();
            }
        }
        if sent != expected {
            failures.push(format!(
                "a press for {asked:?} comes back as the declared action, got {sent:?}"
            ));
        }
    }
    if !is_error(&core.submit_action(&form, &button, Some("somethingElse"))) {
        failures.push("a press for an action the component does not declare is refused".to_owned());
    }
    if !is_error(&core.submit_action(&form, &ComponentId::new("nope"), None)) {
        failures.push("a press on an unknown component is refused".to_owned());
    }
    if !is_error(&core.submit_action(&SurfaceId::new("nope"), &button, None)) {
        failures.push("a press on an unknown surface is refused".to_owned());
    }

    let calls = renderer.calls().len();
    let sent = core.edit_input(
        &form,
        &ComponentId::new("name"),
        Value::String("Grace".into()),
    );
    if !sent.is_empty() {
        failures.push(format!(
            "an edit of a known input is accepted, got {sent:?}"
        ));
    }
    if renderer.calls().len() != calls {
        failures.push("an edit is not echoed to the component the person edited".to_owned());
    }
    if !is_error(&core.edit_input(&form, &ComponentId::new("nope"), Value::Null)) {
        failures.push("an edit of an unknown component is refused".to_owned());
    }
    if !is_error(&core.edit_input(
        &SurfaceId::new("nope"),
        &ComponentId::new("name"),
        Value::Null,
    )) {
        failures.push("an edit on an unknown surface is refused".to_owned());
    }
    failures
}

/// The refusals: a bad version, an unknown surface, a duplicate surface, a bad path.
fn refusal_cases(make: &impl Fn(Arc<dyn RendererSink>) -> Arc<dyn Inbound>) -> Vec<String> {
    let mut failures = Vec::new();
    let renderer = Arc::new(FakeRenderer::new());
    let core = make(Arc::clone(&renderer) as Arc<dyn RendererSink>);

    let bad_version =
        message(r#"{"version":"0.9","createSurface":{"surfaceId":"s","catalogId":"c"}}"#);
    if !is_error(&core.receive(&bad_version)) {
        failures.push("a message of another version is refused".to_owned());
    }

    let unknown =
        message(r#"{"version":"1.0","updateComponents":{"surfaceId":"nope","components":[]}}"#);
    if !is_error(&core.receive(&unknown)) {
        failures.push("an update to an unknown surface is refused".to_owned());
    }

    let create = message(r#"{"version":"1.0","createSurface":{"surfaceId":"s","catalogId":"c"}}"#);
    let _ = core.receive(&create);
    if !is_error(&core.receive(&create)) {
        failures.push("a duplicate surface is refused".to_owned());
    }

    let bad_path = message(
        r#"{"version":"1.0","updateDataModel":{"surfaceId":"s","path":"contact","value":1}}"#,
    );
    if !is_error(&core.receive(&bad_path)) {
        failures.push("a relative data model path is refused".to_owned());
    }

    let delete = message(r#"{"version":"1.0","deleteSurface":{"surfaceId":"nope"}}"#);
    if !is_error(&core.receive(&delete)) {
        failures.push("a delete of an unknown surface is refused".to_owned());
    }

    failures
}

fn is_error(sent: &[RendererMessage]) -> bool {
    matches!(sent, [RendererMessage::Error(_)])
}

fn expect(condition: bool, what: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(format!("expected {what}"))
    }
}

/// Runs [`run_conformance`] as a test, for a core built by `make`.
///
/// ```ignore
/// agent2ui_testkit::inbound_conformance!(|renderer| Arc::new(MemoryInbound::new(renderer)));
/// ```
#[macro_export]
macro_rules! inbound_conformance {
    ($make:expr) => {
        #[test]
        fn inbound_conformance() {
            if let Err(why) = $crate::run_conformance($make) {
                panic!("the A2UI conformance suite failed:\n{why}");
            }
        }
    };
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, reason = "a test that cannot set up should panic")]

    use super::*;

    inbound_conformance!(|renderer| Arc::new(MemoryInbound::new(renderer)));

    #[test]
    fn the_suite_catches_a_core_that_draws_nothing() {
        struct Silent;
        impl Inbound for Silent {
            fn receive(&self, _message: &Message) -> Vec<RendererMessage> {
                Vec::new()
            }
            fn edit_input(
                &self,
                _surface_id: &SurfaceId,
                _component_id: &ComponentId,
                _value: Value,
            ) -> Vec<RendererMessage> {
                Vec::new()
            }
            fn submit_action(
                &self,
                _surface_id: &SurfaceId,
                _component_id: &ComponentId,
                _action: Option<&str>,
            ) -> Vec<RendererMessage> {
                Vec::new()
            }
        }
        let result = run_conformance(|_renderer| Arc::new(Silent));
        assert!(
            result.is_err(),
            "a core that draws nothing must fail the suite"
        );
    }

    /// The surface each golden sequence ends in, written to `expected/<name>.surfaces.json`.
    ///
    /// A renderer's own tests may read `expected/<name>.view.json`, and
    /// [`the_expected_views_agree_with_the_expected_surfaces`] holds the two together.
    /// `UPDATE_A2UI_EXPECTED=1` rewrites the files; otherwise a difference fails the test.
    #[test]
    #[allow(
        clippy::expect_used,
        clippy::unwrap_used,
        reason = "a test reads and writes its own fixtures"
    )]
    fn the_expected_surfaces_match_the_golden_sequences() {
        let dir = golden::DIR;
        for name in golden::WITH_VIEWS {
            let renderer = Arc::new(FakeRenderer::new());
            let core = MemoryInbound::new(Arc::clone(&renderer) as Arc<dyn RendererSink>);
            for message in &golden::messages(name) {
                assert!(
                    core.receive(message).is_empty(),
                    "{name}: a message was refused"
                );
            }
            let surface = core.surfaces().into_values().next().expect("one surface");
            let actual = serde_json::to_value(&surface).unwrap();
            let path = format!("{dir}/expected/{name}.surfaces.json");
            if std::env::var_os("UPDATE_A2UI_EXPECTED").is_some() {
                std::fs::create_dir_all(format!("{dir}/expected")).unwrap();
                let text = serde_json::to_string_pretty(&actual).unwrap();
                std::fs::write(&path, format!("{text}\n")).unwrap();
            }
            let expected = golden::json(&format!("expected/{name}.surfaces.json"));
            assert_eq!(
                actual, expected,
                "{name}: rerun with UPDATE_A2UI_EXPECTED=1"
            );
        }
    }

    /// The ids a component names as its children: `children`, or the single `child`.
    fn surface_children(component: &serde_json::Value) -> Vec<String> {
        let mut ids = Vec::new();
        if let Some(list) = component.get("children").and_then(|c| c.as_array()) {
            ids.extend(list.iter().filter_map(|c| c.as_str().map(str::to_owned)));
        }
        if let Some(id) = component.get("child").and_then(|c| c.as_str()) {
            ids.push(id.to_owned());
        }
        ids
    }

    /// `expected/<name>.view.json`, which a renderer reads, and `expected/<name>.surfaces.json`, which
    /// the core writes, name the same nodes: ids, kinds, children and root.
    ///
    /// They may differ only where the view is the core's judgement and the surface is the raw
    /// protocol: a node's `status` and resolved `props` exist only in the view, and a node whose
    /// status is `cycle` has no `childIds` in the view (the core cuts the edge that closes the
    /// loop) while the surface keeps the `children` the agent sent. The `readOnly` flag is the
    /// host's decision and is not in the surface.
    #[test]
    #[allow(
        clippy::expect_used,
        clippy::unwrap_used,
        reason = "a test reads its own fixtures"
    )]
    fn the_expected_views_agree_with_the_expected_surfaces() {
        for name in golden::WITH_VIEWS {
            let (surface, view) = (
                golden::json(&format!("expected/{name}.surfaces.json")),
                golden::json(&format!("expected/{name}.view.json")),
            );
            assert_eq!(surface["id"], view["surfaceId"], "{name}: the surface id");

            let components = surface["components"].as_object().expect("components");
            let nodes = view["upserted"].as_array().expect("upserted");
            let node_ids: std::collections::BTreeSet<&str> =
                nodes.iter().map(|n| n["id"].as_str().unwrap()).collect();
            let component_ids: std::collections::BTreeSet<&str> =
                components.keys().map(String::as_str).collect();
            assert_eq!(node_ids, component_ids, "{name}: the node ids");

            for node in nodes {
                let id = node["id"].as_str().unwrap();
                let component = &components[id];
                assert_eq!(
                    component["component"], node["kind"],
                    "{name}/{id}: the kind"
                );
                let view_children: Vec<String> = node["childIds"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|c| c.as_str().unwrap().to_owned())
                    .collect();
                // The core cuts a loop's closing edge, and every edge of a node it does not draw.
                let expected_children = if node["status"] == "ok" {
                    surface_children(component)
                } else {
                    Vec::new()
                };
                assert_eq!(
                    view_children, expected_children,
                    "{name}/{id}: the children"
                );
            }

            let root = if components.contains_key("root") {
                serde_json::json!("root")
            } else {
                serde_json::Value::Null
            };
            assert_eq!(view["rootId"], root, "{name}: the root");
        }
    }

    #[test]
    fn the_fake_renderer_folds_the_patches_it_was_given() {
        let renderer = FakeRenderer::new();
        let id = SurfaceId::new("s");
        let node = |text: &str| Node {
            id: ComponentId::new("root"),
            kind: "text".to_owned(),
            status: NodeStatus::Ok,
            props: BTreeMap::from([("text".to_owned(), Value::String(text.to_owned()))]),
            child_ids: Vec::new(),
        };
        let patch = |revision, upserted, deleted| ViewPatch {
            surface_id: id.clone(),
            revision,
            upserted,
            removed: Vec::new(),
            root_id: Some(ComponentId::new("root")),
            read_only: false,
            deleted,
        };
        renderer.apply(&patch(1, vec![node("hi")], false));
        renderer.apply(&patch(2, vec![node("hello")], false));
        let view = renderer.view(&id).expect("the surface is drawn");
        assert_eq!(view.revision, 2);
        assert_eq!(
            view.nodes[&ComponentId::new("root")].props["text"],
            Value::String("hello".to_owned())
        );
        renderer.apply(&patch(3, Vec::new(), true));
        assert!(renderer.views().is_empty());
        assert_eq!(
            renderer.calls(),
            vec![
                RenderCall::Applied(id.clone(), 1),
                RenderCall::Applied(id.clone(), 2),
                RenderCall::Deleted(id, 3),
            ]
        );
    }
}

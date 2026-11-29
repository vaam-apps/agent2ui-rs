//! The engine: it keeps the surfaces, and tells the renderer what changed.

use std::cell::{Cell, RefCell, RefMut};
use std::collections::{BTreeMap, VecDeque};

use agent2ui_domain::view::{NodeStatus, Value, View, ViewPatch};
use agent2ui_domain::{
    A2uiError, Component, ComponentId, ComponentSpec, CreateSurface, DataModel, Message, Operation,
    RendererMessage, Surface, SurfaceId, UserAction, VERSION,
};
use agent2ui_ports::{Catalogue, Clock, Inbound, RendererSink};

use crate::resolve::{Calls, build_view, resolve, resolve_lenient};

/// What the core keeps for one surface.
struct SurfaceState {
    surface: Surface,
    /// What the person typed into components whose value is not bound to the data model, by id.
    edits: BTreeMap<ComponentId, serde_json::Value>,
    /// The view as the renderer last saw it: the baseline every patch is a diff against.
    view: View,
    read_only: bool,
}

/// How many deleted surfaces keep their last revision. Past it the oldest is forgotten, and its
/// revision is folded into [`State::floor`].
const MAX_RETIRED: usize = 64;

thread_local! {
    /// True on a thread that is inside a sink's `apply`. It is per thread, not per engine: a sink
    /// that drives another engine from inside `apply` is refused too, which is the conservative
    /// reading of "must not call back into the core".
    static IN_APPLY: Cell<bool> = const { Cell::new(false) };
}

/// Sets [`IN_APPLY`] for its lifetime, also when `apply` panics.
struct ApplyGuard;

impl ApplyGuard {
    fn enter() -> Self {
        IN_APPLY.with(|flag| flag.set(true));
        Self
    }
}

impl Drop for ApplyGuard {
    fn drop(&mut self) {
        IN_APPLY.with(|flag| flag.set(false));
    }
}

#[derive(Default)]
struct State {
    surfaces: BTreeMap<SurfaceId, SurfaceState>,
    /// The last revision of a deleted surface, so a surface created again under the same id
    /// continues the numbering and the renderer never sees a revision go back. At most
    /// [`MAX_RETIRED`] are kept.
    retired: BTreeMap<SurfaceId, u64>,
    /// The deleted surfaces in the order they were deleted, to forget the oldest first.
    retired_order: VecDeque<SurfaceId>,
    /// The highest revision of a surface whose entry was forgotten. A surface made again starts
    /// at least here, so a forgotten id still never goes back; a revision only has to grow.
    floor: u64,
}

impl State {
    /// The revision a surface made now starts from.
    fn take_revision(&mut self, id: &SurfaceId) -> u64 {
        self.retired_order.retain(|retired| retired != id);
        self.retired.remove(id).unwrap_or(0).max(self.floor)
    }

    /// Remembers the last revision of a deleted surface, forgetting the oldest past the bound.
    fn retire(&mut self, id: &SurfaceId, revision: u64) {
        self.retired_order.retain(|retired| retired != id);
        self.retired_order.push_back(id.clone());
        self.retired.insert(id.clone(), revision);
        while self.retired_order.len() > MAX_RETIRED {
            if let Some(oldest) = self.retired_order.pop_front()
                && let Some(forgotten) = self.retired.remove(&oldest)
            {
                self.floor = self.floor.max(forgotten);
            }
        }
    }
}

/// The engine: reads v1.0 messages, keeps the surfaces and their data models, resolves the
/// bindings, and hands the renderer minimal view patches.
///
/// It implements [`Inbound`] and is generic over its three outbound ports: it draws through a
/// [`RendererSink`], stamps actions with a [`Clock`], and judges components against a
/// [`Catalogue`]. State is in one `RefCell` that is borrowed while the sink is called, so patches reach
/// it in order. The engine is `Send` and not `Sync`: a host that shares one across threads locks it
/// itself. A sink that calls back into the engine from `apply` is refused: the call returns [`A2uiError::Reentrant`] (an `error`
/// message, or an `Err` for [`Engine::set_read_only`]).
pub struct Engine<S, C, K> {
    sink: S,
    clock: C,
    catalogue: K,
    state: RefCell<State>,
}

impl<S: RendererSink, C: Clock, K: Catalogue> Engine<S, C, K> {
    /// An engine that draws through `sink`, stamps actions with `clock`, and judges components
    /// against `catalogue`.
    #[must_use]
    pub fn new(sink: S, clock: C, catalogue: K) -> Self {
        Self {
            sink,
            clock,
            catalogue,
            state: RefCell::new(State::default()),
        }
    }

    /// The sink the engine draws through.
    #[must_use]
    pub fn sink(&self) -> &S {
        &self.sink
    }

    /// The host decides that a surface is read-only (or not): the person may not edit or press
    /// anything on it, and the renderer is told with a patch. It is the host's decision, never the
    /// agent's, so no message sets it.
    ///
    /// # Errors
    /// [`A2uiError::UnknownSurface`] when the surface does not exist.
    pub fn set_read_only(&self, surface_id: &SurfaceId, read_only: bool) -> Result<(), A2uiError> {
        if IN_APPLY.with(Cell::get) {
            return Err(A2uiError::Reentrant);
        }
        let mut state = self.lock()?;
        let surface = state
            .surfaces
            .get_mut(surface_id)
            .ok_or_else(|| A2uiError::UnknownSurface(surface_id.clone()))?;
        surface.read_only = read_only;
        self.publish(surface_id, surface, false);
        Ok(())
    }

    /// The refusal of a call made from inside `apply`, or `None` on any other thread.
    fn reentrant(surface_id: &SurfaceId, path: &str) -> Option<Vec<RendererMessage>> {
        IN_APPLY
            .with(Cell::get)
            .then(|| refuse(&A2uiError::Reentrant, surface_id, path))
    }

    /// Hands the renderer one patch, flagging the thread so a call back is refused.
    fn apply(&self, patch: &ViewPatch) {
        let _inside = ApplyGuard::enter();
        self.sink.apply(patch);
    }

    /// The state, for the length of one call. The engine is not `Sync`, so only a call made from inside a
    /// callback of this very call (the sink's `apply`, the clock, the catalogue) can find it borrowed, and that
    /// call is refused as [`A2uiError::Reentrant`].
    fn lock(&self) -> Result<RefMut<'_, State>, A2uiError> {
        self.state
            .try_borrow_mut()
            .map_err(|_| A2uiError::Reentrant)
    }

    /// The view of a surface as it is now, with the revision of the last patch.
    fn view_of(&self, surface: &SurfaceState) -> View {
        let mut view = build_view(
            &surface.surface,
            &surface.edits,
            &self.catalogue,
            surface.read_only,
        );
        view.revision = surface.view.revision;
        view
    }

    /// Diffs the surface against the view the renderer holds, and sends the patch when there is
    /// one. `first` sends a patch even when empty: the surface exists, and the renderer is told.
    fn publish(&self, id: &SurfaceId, surface: &mut SurfaceState, first: bool) {
        let next = self.view_of(surface);
        // The baseline is taken, not cloned: `send` puts `next` in its place before the sink runs.
        let baseline = std::mem::take(&mut surface.view);
        self.send(id, surface, &baseline, next, first);
    }

    /// Sends the patch from `baseline` to `next`, and makes `next` what the renderer holds.
    fn send(
        &self,
        id: &SurfaceId,
        surface: &mut SurfaceState,
        baseline: &View,
        mut next: View,
        first: bool,
    ) {
        let patch = baseline.diff(&next, id).or_else(|| {
            first.then(|| ViewPatch {
                surface_id: id.clone(),
                revision: baseline.revision + 1,
                upserted: Vec::new(),
                removed: Vec::new(),
                root_id: next.root_id.clone(),
                read_only: next.read_only,
                deleted: false,
            })
        });
        next.revision = patch
            .as_ref()
            .map_or(baseline.revision, |patch| patch.revision);
        // The baseline moves before the renderer is called: if `apply` panics, the core already
        // holds what it meant to send, and the next change goes out with a fresh revision.
        surface.view = next;
        if let Some(patch) = &patch {
            self.apply(patch);
        }
    }

    fn create(&self, state: &mut State, create: CreateSurface) -> Result<(), A2uiError> {
        if create.surface_id.as_str().is_empty() {
            return Err(A2uiError::Invalid {
                version: VERSION.to_owned(),
                reason: "a surface id must not be empty".to_owned(),
            });
        }
        if state.surfaces.contains_key(&create.surface_id) {
            return Err(A2uiError::DuplicateSurface(create.surface_id.clone()));
        }
        let CreateSurface {
            surface_id,
            catalog_id,
            send_data_model,
            components,
            data_model,
            metadata,
        } = create;
        let mut surface = Surface::new(surface_id.clone(), catalog_id);
        surface.send_data_model = send_data_model;
        surface.metadata = metadata;
        // v1.0: the data model is applied first, so the components bind against it.
        if let Some(data_model) = data_model {
            surface.data_model = DataModel::from_value(data_model);
        }
        if let Some(components) = components {
            surface.upsert_components(components);
        }
        let revision = state.take_revision(&surface_id);
        let held = SurfaceState {
            surface,
            edits: BTreeMap::new(),
            view: View {
                revision,
                ..View::default()
            },
            read_only: false,
        };
        // The surface is kept before the renderer hears of it, so a panic in `apply` leaves it
        // known to the core.
        let held = state.surfaces.entry(surface_id.clone()).or_insert(held);
        self.publish(&surface_id, held, true);
        Ok(())
    }

    fn update_components(
        &self,
        state: &mut State,
        surface_id: &SurfaceId,
        components: Vec<Component>,
    ) -> Result<(), A2uiError> {
        let held = state
            .surfaces
            .get_mut(surface_id)
            .ok_or_else(|| A2uiError::UnknownSurface(surface_id.clone()))?;
        // The agent has said what these components hold: its value wins over the person's edit.
        for component in &components {
            held.edits.remove(&component.id);
        }
        held.surface.upsert_components(components);
        self.publish(surface_id, held, false);
        Ok(())
    }

    fn update_data_model(
        &self,
        state: &mut State,
        surface_id: &SurfaceId,
        path: Option<&str>,
        value: serde_json::Value,
    ) -> Result<(), A2uiError> {
        let held = state
            .surfaces
            .get_mut(surface_id)
            .ok_or_else(|| A2uiError::UnknownSurface(surface_id.clone()))?;
        held.surface.data_model.apply(path, value)?;
        self.publish(surface_id, held, false);
        Ok(())
    }

    fn delete(&self, state: &mut State, surface_id: &SurfaceId) -> Result<(), A2uiError> {
        let held = state
            .surfaces
            .remove(surface_id)
            .ok_or_else(|| A2uiError::UnknownSurface(surface_id.clone()))?;
        let revision = held.view.revision + 1;
        state.retire(surface_id, revision);
        self.apply(&ViewPatch {
            surface_id: surface_id.clone(),
            revision,
            upserted: Vec::new(),
            removed: Vec::new(),
            root_id: None,
            read_only: held.read_only,
            deleted: true,
        });
        Ok(())
    }

    /// A surface the person may act on: it exists and the host has not made it read-only.
    fn actionable<'a>(
        state: &'a mut State,
        surface_id: &SurfaceId,
    ) -> Result<&'a mut SurfaceState, A2uiError> {
        let held = state
            .surfaces
            .get_mut(surface_id)
            .ok_or_else(|| A2uiError::UnknownSurface(surface_id.clone()))?;
        if held.read_only {
            return Err(A2uiError::ReadOnly(surface_id.clone()));
        }
        Ok(held)
    }

    fn edit(
        &self,
        state: &mut State,
        surface_id: &SurfaceId,
        component_id: &ComponentId,
        value: &Value,
    ) -> Result<(), A2uiError> {
        let held = Self::actionable(state, surface_id)?;
        let component = held
            .surface
            .components
            .get(component_id)
            .ok_or_else(|| A2uiError::UnknownComponent(component_id.clone()))?;
        let not_editable = || A2uiError::NotEditable(component_id.clone());
        let property = self
            .catalogue
            .spec(&component.kind)
            .and_then(ComponentSpec::edit)
            .ok_or_else(not_editable)?;
        // A node that is not drawn as it is (invalid, unknown, cut) has nothing to edit.
        if held
            .view
            .nodes
            .get(component_id)
            .is_none_or(|node| node.status != NodeStatus::Ok)
        {
            return Err(not_editable());
        }
        let json = value.to_json();
        // A bound value is written to the data model, which every binding to it reads; an unbound
        // one is kept beside it, until the agent says the component again. A binding is only
        // written through when its path is a string that starts with `/` and names something
        // below the root: `""`, `"/"`, a non-string and a missing path are not editable, so an
        // edit can never replace the whole data model.
        match component.properties.get(property) {
            Some(serde_json::Value::Object(binding)) if binding.contains_key("@path") => {
                let path = binding
                    .get("@path")
                    .and_then(serde_json::Value::as_str)
                    .filter(|path| path.starts_with('/') && path.len() > 1)
                    .ok_or_else(not_editable)?;
                held.surface.data_model.apply(Some(path), json)?;
            }
            _ => {
                held.edits.insert(component_id.clone(), json);
            }
        }
        // No echo: the renderer already shows what the person typed, so its baseline takes the
        // value first and only what else changed (a node bound to the same path) is sent.
        let next = self.view_of(held);
        let mut baseline = std::mem::take(&mut held.view);
        if let Some(node) = baseline.nodes.get_mut(component_id)
            && node.status == NodeStatus::Ok
        {
            node.props.insert(property.to_owned(), value.clone());
        }
        self.send(surface_id, held, &baseline, next, false);
        Ok(())
    }

    fn press(
        &self,
        state: &mut State,
        surface_id: &SurfaceId,
        component_id: &ComponentId,
        asked: Option<&str>,
    ) -> Result<(UserAction, Vec<String>), A2uiError> {
        // Checked first so the shared borrow of every surface below (the `sendDataModel` metadata)
        // is taken only for a surface the person may act on; the mutable borrow follows.
        Self::actionable(state, surface_id)?;
        let metadata = Self::data_model_metadata(&state.surfaces);
        let held = Self::actionable(state, surface_id)?;
        let component = held
            .surface
            .components
            .get(component_id)
            .ok_or_else(|| A2uiError::UnknownComponent(component_id.clone()))?;
        let event = component
            .properties
            .get("action")
            .and_then(|action| action.get("event"));
        let declared = event
            .and_then(|event| event.get("name"))
            .or_else(|| component.properties.get("actionId"))
            .and_then(serde_json::Value::as_str);
        let Some(name) = declared.filter(|name| asked.is_none_or(|asked| asked == *name)) else {
            return Err(A2uiError::UndeclaredAction {
                component: component_id.clone(),
                action: asked.unwrap_or_default().to_owned(),
            });
        };
        let model = &held.surface.data_model;
        let mut unresolved = Vec::new();
        let (context, user_message) = match event {
            // The agent's own context, with its bindings resolved now, at the press. A binding
            // that cannot be resolved is `null` for its own key only, and is reported.
            Some(event) => {
                let context = event.get("context").map_or_else(
                    || Value::Map(BTreeMap::new()),
                    |context| resolve_lenient(context, model, Calls::Null, "", &mut unresolved),
                );
                let message = event
                    .get("userMessage")
                    .and_then(|message| resolve(message, model, Calls::Null).ok())
                    .and_then(|message| message.as_str().map(str::to_owned));
                (context.to_json(), message)
            }
            // The catalogue's declared action has no context of its own: it carries what the
            // person has put into every input and choice of the surface, as of this moment.
            None => (self.snapshot(held), None),
        };
        let action = UserAction {
            name: name.to_owned(),
            surface_id: surface_id.clone(),
            source_component_id: component_id.clone(),
            timestamp: self.clock.now().to_iso8601(),
            context,
            user_message,
            metadata,
        };
        Ok((action, unresolved))
    }

    /// The value of every input and choice of the surface, by component id: an immutable copy.
    fn snapshot(&self, held: &SurfaceState) -> serde_json::Value {
        let view = self.view_of(held);
        let values = held
            .surface
            .components
            .values()
            .filter_map(|component| {
                let property = self.catalogue.spec(&component.kind)?.edit()?;
                let value = view.nodes.get(&component.id)?.props.get(property)?;
                Some((component.id.to_string(), value.to_json()))
            })
            .collect();
        serde_json::Value::Object(values)
    }

    /// `sendDataModel`: the data model of every surface that asks for it, as transport metadata.
    ///
    /// The key and the shape follow v0.9's client data model (a version and the models by
    /// surface id); neither is checked against v1.0 (*unverified*).
    fn data_model_metadata(
        surfaces: &BTreeMap<SurfaceId, SurfaceState>,
    ) -> Option<serde_json::Value> {
        let models: serde_json::Map<String, serde_json::Value> = surfaces
            .iter()
            .filter(|(_, held)| held.surface.send_data_model)
            .map(|(id, held)| (id.to_string(), held.surface.data_model.value().clone()))
            .collect();
        (!models.is_empty()).then(|| {
            serde_json::json!({
                "a2uiRendererDataModel": {"version": VERSION, "surfaces": models}
            })
        })
    }
}

/// The renderer's `error` message for a refused part.
fn refuse(error: &A2uiError, surface_id: &SurfaceId, path: &str) -> Vec<RendererMessage> {
    vec![RendererMessage::Error(
        error.report(surface_id.clone(), path),
    )]
}

impl<S: RendererSink, C: Clock, K: Catalogue> Inbound for Engine<S, C, K> {
    fn receive(&self, message: &Message) -> Vec<RendererMessage> {
        self.receive_owned(message.clone())
    }

    fn receive_owned(&self, message: Message) -> Vec<RendererMessage> {
        if message.version != VERSION {
            let error = A2uiError::Invalid {
                version: message.version.clone(),
                reason: format!("this core speaks {VERSION}"),
            };
            return refuse(&error, message.surface_id(), "/");
        }
        if let Some(refused) = Self::reentrant(message.surface_id(), "/") {
            return refused;
        }
        let mut state = match self.lock() {
            Ok(state) => state,
            Err(error) => return refuse(&error, message.surface_id(), "/"),
        };
        let (surface_id, path, result) = match message.operation {
            Operation::CreateSurface(create) => {
                let surface_id = create.surface_id.clone();
                let result = self.create(&mut state, create);
                (surface_id, String::from("/"), result)
            }
            Operation::UpdateComponents(update) => {
                let result =
                    self.update_components(&mut state, &update.surface_id, update.components);
                (update.surface_id, String::from("/components"), result)
            }
            Operation::UpdateDataModel(update) => {
                let result = self.update_data_model(
                    &mut state,
                    &update.surface_id,
                    update.path.as_deref(),
                    update.value,
                );
                (update.surface_id, update.path.unwrap_or_default(), result)
            }
            Operation::DeleteSurface(delete) => {
                let result = self.delete(&mut state, &delete.surface_id);
                (delete.surface_id, String::from("/"), result)
            }
        };
        match result {
            Ok(()) => Vec::new(),
            Err(error) => refuse(&error, &surface_id, &path),
        }
    }

    fn edit_input(
        &self,
        surface_id: &SurfaceId,
        component_id: &ComponentId,
        value: Value,
    ) -> Vec<RendererMessage> {
        if let Some(refused) = Self::reentrant(surface_id, &format!("/components/{component_id}")) {
            return refused;
        }
        let mut state = match self.lock() {
            Ok(state) => state,
            Err(error) => {
                return refuse(&error, surface_id, &format!("/components/{component_id}"));
            }
        };
        match self.edit(&mut state, surface_id, component_id, &value) {
            Ok(()) => Vec::new(),
            Err(error) => refuse(&error, surface_id, &format!("/components/{component_id}")),
        }
    }

    fn submit_action(
        &self,
        surface_id: &SurfaceId,
        component_id: &ComponentId,
        action: Option<&str>,
    ) -> Vec<RendererMessage> {
        if let Some(refused) = Self::reentrant(surface_id, &format!("/components/{component_id}")) {
            return refused;
        }
        let mut state = match self.lock() {
            Ok(state) => state,
            Err(error) => {
                return refuse(&error, surface_id, &format!("/components/{component_id}"));
            }
        };
        match self.press(&mut state, surface_id, component_id, action) {
            Ok((action, unresolved)) => {
                let path = format!("/components/{component_id}/action/event/context");
                let mut sent: Vec<RendererMessage> = unresolved
                    .into_iter()
                    .flat_map(|key| {
                        let error = A2uiError::UnresolvedContext(key.clone());
                        refuse(&error, surface_id, &format!("{path}/{key}"))
                    })
                    .collect();
                sent.push(RendererMessage::Action(action));
                sent
            }
            Err(error) => refuse(&error, surface_id, &format!("/components/{component_id}")),
        }
    }
}

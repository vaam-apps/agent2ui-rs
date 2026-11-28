#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "a test that cannot set up should panic"
)]

use std::collections::BTreeMap;
use std::sync::Arc;

use agent2ui_catalogue::StaticCatalogue;
use agent2ui_domain::view::{Node, NodeStatus, Value, ViewPatch};
use agent2ui_domain::{
    ComponentId, ComponentSpec, Message, RendererMessage, SurfaceId, UserAction,
};
use agent2ui_ports::{Inbound, RendererSink};
use agent2ui_testkit::{FakeRenderer, FixedClock, golden};
use serde_json::json;

use super::{Engine, MAX_DEPTH};

agent2ui_testkit::inbound_conformance!(|renderer| Arc::new(Engine::new(
    renderer,
    FixedClock(FixedClock::SUITE),
    StaticCatalogue::standard()
)));

type TestEngine = Engine<Arc<FakeRenderer>, FixedClock, StaticCatalogue>;

fn core_with(catalogue: StaticCatalogue) -> (Arc<FakeRenderer>, TestEngine) {
    let renderer = Arc::new(FakeRenderer::new());
    let core = Engine::new(
        Arc::clone(&renderer),
        FixedClock(FixedClock::SUITE),
        catalogue,
    );
    (renderer, core)
}

fn core() -> (Arc<FakeRenderer>, TestEngine) {
    core_with(StaticCatalogue::standard())
}

/// Sends one envelope built from `body` (`{"createSurface": ...}`), and requires no refusal.
fn send(core: &impl Inbound, body: &serde_json::Value) {
    let refused = try_send(core, body);
    assert!(refused.is_empty(), "refused: {refused:?}");
}

fn try_send(core: &impl Inbound, body: &serde_json::Value) -> Vec<RendererMessage> {
    let mut envelope = body.clone();
    envelope["version"] = json!("1.0");
    let message: Message = serde_json::from_value(envelope).expect("a v1.0 envelope");
    core.receive(&message)
}

fn surface(id: &str) -> SurfaceId {
    SurfaceId::new(id)
}

fn component(id: &str) -> ComponentId {
    ComponentId::new(id)
}

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

/// The node `id` of the surface as the renderer holds it.
fn node(renderer: &FakeRenderer, surface_id: &str, id: &str) -> Node {
    renderer
        .view(&surface(surface_id))
        .expect("the surface is drawn")
        .nodes
        .remove(&component(id))
        .expect("the node exists")
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "reads best at the call: one action in, one out"
)]
fn only_action(sent: Vec<RendererMessage>) -> UserAction {
    match sent.as_slice() {
        [RendererMessage::Action(action)] => action.clone(),
        other => panic!("expected one action, got {other:?}"),
    }
}

/// The ids a patch upserts, in order.
fn upserted(patch: &ViewPatch) -> Vec<&str> {
    patch.upserted.iter().map(|node| node.id.as_str()).collect()
}

#[test]
fn every_golden_sequence_ends_in_the_expected_view() {
    for name in golden::WITH_VIEWS {
        let (renderer, core) = core();
        let messages = golden::messages(name);
        let id = messages[0].surface_id().clone();
        for message in &messages {
            assert!(
                core.receive(message).is_empty(),
                "{name}: a message was refused"
            );
        }
        // The agent never says that a surface is read-only: the host does.
        let expected = golden::json(&format!("expected/{name}.view.json"));
        if expected["readOnly"] == json!(true) {
            core.set_read_only(&id, true).expect("the surface exists");
        }
        let view = renderer.view(&id).expect("the surface is drawn");
        let mut actual = serde_json::to_value(view.to_patch(&id)).unwrap();
        // The file is the whole surface as one first patch; the core sent two (the empty surface
        // when it was created, then its components), so only the revision differs.
        actual["revision"] = json!(1);
        assert_eq!(
            actual, expected,
            "{name}: the folded view is the expected view"
        );
    }
}

#[test]
fn the_first_patch_is_the_whole_surface_and_the_next_only_what_changed() {
    let (renderer, core) = core();
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "s", "catalogId": "default"}}),
    );
    let patches = renderer.patches();
    assert_eq!(
        patches.len(),
        1,
        "a surface is announced when it is created"
    );
    assert_eq!((patches[0].revision, patches[0].upserted.len()), (1, 0));
    assert_eq!(patches[0].root_id, None);

    send(
        &core,
        &json!({"updateComponents": {"surfaceId": "s", "components": [
            {"id": "root", "component": "card", "title": "T", "children": ["a", "b"]},
            {"id": "a", "component": "text", "text": {"@path": "/a"}},
            {"id": "b", "component": "text", "text": "fixed"}
        ]}}),
    );
    let patches = renderer.patches();
    assert_eq!(patches[1].revision, 2);
    assert_eq!(upserted(&patches[1]), ["a", "b", "root"]);
    assert_eq!(patches[1].root_id, Some(component("root")));

    // One value changes: one node is in the patch, and the revision grows by one.
    send(
        &core,
        &json!({"updateDataModel": {"surfaceId": "s", "path": "/a", "value": "hello"}}),
    );
    let patches = renderer.patches();
    assert_eq!(patches.len(), 3);
    assert_eq!(patches[2].revision, 3);
    assert_eq!(upserted(&patches[2]), ["a"]);
    assert_eq!(patches[2].upserted[0].props["text"], text("hello"));
    assert!(patches[2].removed.is_empty());

    // Saying the same thing again changes nothing, so nothing is sent and no revision is spent.
    send(
        &core,
        &json!({"updateDataModel": {"surfaceId": "s", "path": "/a", "value": "hello"}}),
    );
    assert_eq!(renderer.patches().len(), 3);

    // An unrelated part of the data model touches no node.
    send(
        &core,
        &json!({"updateDataModel": {"surfaceId": "s", "path": "/elsewhere", "value": 1}}),
    );
    assert_eq!(renderer.patches().len(), 3);
}

#[test]
fn a_surface_deleted_and_made_again_continues_its_revisions() {
    let (renderer, core) = core();
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "s", "catalogId": "c"}}),
    );
    send(&core, &json!({"deleteSurface": {"surfaceId": "s"}}));
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "s", "catalogId": "c"}}),
    );
    let revisions: Vec<u64> = renderer.patches().iter().map(|p| p.revision).collect();
    assert_eq!(
        revisions,
        [1, 2, 3],
        "the renderer never sees a revision go back"
    );
    assert!(renderer.patches()[1].deleted);
    assert!(renderer.view(&surface("s")).is_some());
}

#[test]
fn a_binding_follows_the_data_model_and_a_list_keeps_its_other_items() {
    let (renderer, core) = core();
    send(
        &core,
        &json!({"createSurface": {
            "surfaceId": "s", "catalogId": "c",
            "dataModel": {"items": [{"label": "one"}, {"label": "two"}]},
            "components": [
                {"id": "root", "component": "card", "title": "T", "children": ["first", "second"]},
                {"id": "first", "component": "text", "text": {"@path": "/items/0/label"}},
                {"id": "second", "component": "text", "text": {"@path": "/items/1/label"}}
            ]
        }}),
    );
    assert_eq!(node(&renderer, "s", "first").props["text"], text("one"));
    assert_eq!(node(&renderer, "s", "second").props["text"], text("two"));

    send(
        &core,
        &json!({"updateDataModel": {"surfaceId": "s", "path": "/items/0/label", "value": "uno"}}),
    );
    assert_eq!(node(&renderer, "s", "first").props["text"], text("uno"));
    assert_eq!(
        node(&renderer, "s", "second").props["text"],
        text("two"),
        "the rest of the list is intact"
    );
    let last = renderer.patches().pop().expect("a patch");
    assert_eq!(upserted(&last), ["first"]);

    // A path that leads nowhere resolves to null, and a null at a key deletes it.
    send(
        &core,
        &json!({"updateDataModel": {"surfaceId": "s", "path": "/items/1/label", "value": null}}),
    );
    assert_eq!(node(&renderer, "s", "second").props["text"], Value::Null);
}

#[test]
fn a_binding_that_is_not_a_pointer_makes_one_node_invalid_and_the_rest_draws() {
    let (renderer, core) = core();
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "s", "catalogId": "c", "components": [
            {"id": "root", "component": "card", "title": "T", "children": ["bad", "good"]},
            {"id": "bad", "component": "text", "text": {"@path": "relative"}},
            {"id": "call", "component": "text", "text": {"@call": "formatDate"}},
            {"id": "good", "component": "text", "text": "fine"}
        ]}}),
    );
    assert!(matches!(
        node(&renderer, "s", "bad").status,
        NodeStatus::Invalid(_)
    ));
    assert!(matches!(
        node(&renderer, "s", "call").status,
        NodeStatus::Invalid(why) if why.contains("formatDate")
    ));
    assert_eq!(node(&renderer, "s", "good").status, NodeStatus::Ok);
    assert_eq!(node(&renderer, "s", "root").status, NodeStatus::Ok);
}

#[test]
fn a_missing_property_and_a_children_list_of_the_wrong_shape_are_invalid_nodes() {
    let (renderer, core) = core();
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "s", "catalogId": "c", "components": [
            {"id": "root", "component": "card", "title": "T", "children": ["no_text", "bad_kids"]},
            {"id": "no_text", "component": "text"},
            {"id": "bad_kids", "component": "card", "title": "T", "children": {"componentId": "x"}}
        ]}}),
    );
    assert_eq!(
        node(&renderer, "s", "no_text").status,
        NodeStatus::Invalid("missing property `text`".to_owned())
    );
    let bad = node(&renderer, "s", "bad_kids");
    assert!(matches!(bad.status, NodeStatus::Invalid(_)));
    assert!(bad.child_ids.is_empty());
}

#[test]
fn table_cells_become_strings() {
    let (renderer, core) = core();
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "s", "catalogId": "c", "components": [
            {"id": "root", "component": "table", "columns": ["a", "b", "c"],
             "rows": [["x", 14, true], ["y", 0.5, false]]}
        ]}}),
    );
    let table = node(&renderer, "s", "root");
    assert_eq!(table.status, NodeStatus::Ok);
    assert_eq!(
        serde_json::to_value(&table.props["rows"]).unwrap(),
        json!([["x", "14", "true"], ["y", "0.5", "false"]])
    );
}

#[test]
fn a_loop_is_cut_where_it_closes_and_a_self_reference_is_a_loop() {
    let (renderer, core) = core();
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "s", "catalogId": "c", "components": [
            {"id": "root", "component": "card", "title": "T", "children": ["a", "root"]},
            {"id": "a", "component": "card", "title": "A", "children": ["b"]},
            {"id": "b", "component": "card", "title": "B", "children": ["a"]},
            {"id": "alone", "component": "card", "title": "Alone", "children": ["alone"]}
        ]}}),
    );
    // root names itself: it is the node whose edge closes the loop.
    assert_eq!(node(&renderer, "s", "root").status, NodeStatus::Cycle);
    assert!(node(&renderer, "s", "root").child_ids.is_empty());
    // a and b loop between them, and a is where the walk entered, so b closes it.
    assert_eq!(node(&renderer, "s", "a").status, NodeStatus::Ok);
    assert_eq!(node(&renderer, "s", "b").status, NodeStatus::Cycle);
    // A node no path from the root reaches is judged too.
    assert_eq!(node(&renderer, "s", "alone").status, NodeStatus::Cycle);
}

#[test]
fn a_surface_nested_deeper_than_the_cap_is_cut_and_a_shared_node_is_not_a_loop() {
    let (renderer, core) = core();
    let depth = MAX_DEPTH + 10;
    let mut components =
        vec![json!({"id": "root", "component": "card", "title": "0", "children": ["n1"]})];
    for level in 1..=depth {
        let child = if level < depth {
            json!([format!("n{}", level + 1)])
        } else {
            json!([])
        };
        components.push(
            json!({"id": format!("n{level}"), "component": "card", "title": level.to_string(), "children": child}),
        );
    }
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "deep", "catalogId": "c", "components": components}}),
    );
    // The root is depth 1, so n(MAX_DEPTH - 1) is the deepest drawn, and the next is cut.
    let drawn = format!("n{}", MAX_DEPTH - 1);
    let cut = format!("n{MAX_DEPTH}");
    assert_eq!(node(&renderer, "deep", &drawn).status, NodeStatus::Ok);
    assert_eq!(node(&renderer, "deep", &cut).status, NodeStatus::Cycle);
    assert!(node(&renderer, "deep", &cut).child_ids.is_empty());

    // Two parents naming one child draws it twice; it is not a loop.
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "shared", "catalogId": "c", "components": [
            {"id": "root", "component": "card", "title": "T", "children": ["l", "r"]},
            {"id": "l", "component": "card", "title": "L", "children": ["leaf"]},
            {"id": "r", "component": "card", "title": "R", "children": ["leaf"]},
            {"id": "leaf", "component": "text", "text": "x"}
        ]}}),
    );
    for id in ["root", "l", "r", "leaf"] {
        assert_eq!(node(&renderer, "shared", id).status, NodeStatus::Ok, "{id}");
    }
}

#[test]
fn a_catalogue_names_the_kinds_the_core_calls_known() {
    let (renderer, core) = core_with(StaticCatalogue::default().with("Card", ComponentSpec::new()));
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "s", "catalogId": "c", "components": [
            {"id": "root", "component": "Card", "child": "other"},
            {"id": "other", "component": "card", "title": "lowercase"}
        ]}}),
    );
    assert_eq!(node(&renderer, "s", "root").status, NodeStatus::Ok);
    assert_eq!(node(&renderer, "s", "other").status, NodeStatus::Unknown);
}

// ---- the person: edits and presses ----

fn form(core: &impl Inbound) {
    send(
        core,
        &json!({"createSurface": {"surfaceId": "f", "catalogId": "c",
        "dataModel": {"name": "Ada"},
        "components": [
            {"id": "root", "component": "card", "title": "Form",
             "children": ["name", "mirror", "plain", "day", "go"]},
            {"id": "name", "component": "input", "label": "Name", "value": {"@path": "/name"}},
            {"id": "mirror", "component": "text", "text": {"@path": "/name"}},
            {"id": "plain", "component": "input", "label": "Plain", "value": "4"},
            {"id": "day", "component": "choices", "label": "Day", "selectedId": "tue",
             "options": [{"id": "tue", "label": "Tue"}, {"id": "thu", "label": "Thu"}],
             "actionId": "chooseDay"},
            {"id": "go", "component": "button", "label": "Go", "actionId": "book"}
        ]}}),
    );
}

#[test]
fn an_edit_is_kept_in_the_data_model_and_not_echoed_to_the_component_edited() {
    let (renderer, core) = core();
    form(&core);
    let before = renderer.patches().len();

    let sent = core.edit_input(&surface("f"), &component("name"), text("Grace"));
    assert!(sent.is_empty());
    let patches = renderer.patches();
    assert_eq!(patches.len(), before + 1);
    let patch = &patches[before];
    // The input the person typed in is not in the patch; the text bound to the same path is.
    assert_eq!(upserted(patch), ["mirror"]);
    assert_eq!(patch.upserted[0].props["text"], text("Grace"));
    // The patches folded by a renderer still say "Ada" for the input: its widget holds what the
    // person typed, and the core's data model holds it too, which a press shows.
    assert_eq!(node(&renderer, "f", "name").props["value"], text("Ada"));
    let action = only_action(core.submit_action(&surface("f"), &component("go"), None));
    assert_eq!(action.context["name"], json!("Grace"));

    // The same edit again changes nothing anywhere: no patch.
    core.edit_input(&surface("f"), &component("name"), text("Grace"));
    assert_eq!(renderer.patches().len(), before + 1);
}

#[test]
fn an_edit_of_an_unbound_input_or_a_choice_is_kept_by_the_core() {
    let (renderer, core) = core();
    form(&core);
    let before = renderer.patches().len();
    assert!(
        core.edit_input(&surface("f"), &component("plain"), text("9"))
            .is_empty()
    );
    assert!(
        core.edit_input(&surface("f"), &component("day"), text("thu"))
            .is_empty()
    );
    assert_eq!(
        renderer.patches().len(),
        before,
        "nothing else depends on them"
    );

    let action = only_action(core.submit_action(&surface("f"), &component("go"), None));
    assert_eq!(action.name, "book");
    assert_eq!(
        action.context,
        json!({"name": "Ada", "plain": "9", "day": "thu"}),
        "the snapshot holds every input and choice, as the person left them"
    );
}

#[test]
fn what_the_agent_says_wins_over_what_the_person_typed() {
    let (renderer, core) = core();
    form(&core);
    core.edit_input(&surface("f"), &component("name"), text("Grace"));
    core.edit_input(&surface("f"), &component("plain"), text("9"));
    core.edit_input(&surface("f"), &component("day"), text("thu"));

    // A bound value: the agent writes the data model, and the input follows.
    send(
        &core,
        &json!({"updateDataModel": {"surfaceId": "f", "path": "/name", "value": "Linus"}}),
    );
    let last = renderer.patches().pop().expect("a patch");
    assert_eq!(upserted(&last), ["mirror", "name"]);
    assert_eq!(node(&renderer, "f", "name").props["value"], text("Linus"));

    // An unbound value: the agent says the component again, with the value it had before. The
    // person's edit is gone, and the renderer is told to show the agent's value.
    send(
        &core,
        &json!({"updateComponents": {"surfaceId": "f", "components": [
            {"id": "plain", "component": "input", "label": "Plain", "value": "4"}
        ]}}),
    );
    assert_eq!(node(&renderer, "f", "plain").props["value"], text("4"));
    assert_eq!(upserted(&renderer.patches().pop().unwrap()), ["plain"]);
    // The choice the agent did not touch keeps the person's choice, and is not sent again.
    let action = only_action(core.submit_action(&surface("f"), &component("go"), None));
    assert_eq!(action.context["day"], json!("thu"));
    assert!(
        renderer
            .patches()
            .iter()
            .rev()
            .take(2)
            .all(|p| !upserted(p).contains(&"day"))
    );
}

#[test]
fn an_edit_is_refused_when_there_is_nothing_to_edit() {
    let (_renderer, core) = core();
    form(&core);
    for (surface_id, component_id) in [
        ("nope", "name"),
        ("f", "nope"),
        ("f", "mirror"),
        ("f", "go"),
    ] {
        let sent = core.edit_input(&surface(surface_id), &component(component_id), text("x"));
        assert!(
            matches!(sent.as_slice(), [RendererMessage::Error(_)]),
            "{surface_id}/{component_id}: {sent:?}"
        );
    }
    // A bad binding path is refused, not written.
    send(
        &core,
        &json!({"updateComponents": {"surfaceId": "f", "components": [
            {"id": "name", "component": "input", "label": "Name", "value": {"@path": "relative"}}
        ]}}),
    );
    assert!(matches!(
        core.edit_input(&surface("f"), &component("name"), text("x"))
            .as_slice(),
        [RendererMessage::Error(_)]
    ));
}

#[test]
fn a_read_only_surface_takes_no_edit_and_no_press() {
    let (renderer, core) = core();
    form(&core);
    core.set_read_only(&surface("f"), true)
        .expect("the surface exists");
    let last = renderer.patches().pop().expect("a patch");
    assert!(
        last.read_only && last.upserted.is_empty(),
        "only the flag moves"
    );
    assert!(matches!(
        core.edit_input(&surface("f"), &component("name"), text("x"))
            .as_slice(),
        [RendererMessage::Error(_)]
    ));
    assert!(matches!(
        core.submit_action(&surface("f"), &component("go"), None)
            .as_slice(),
        [RendererMessage::Error(_)]
    ));
    core.set_read_only(&surface("f"), false)
        .expect("the surface exists");
    assert!(
        core.edit_input(&surface("f"), &component("name"), text("x"))
            .is_empty()
    );
    assert!(core.set_read_only(&surface("nope"), true).is_err());
}

#[test]
fn the_catalogues_action_id_is_an_alias_and_only_a_declared_action_goes_out() {
    let (_renderer, core) = core();
    form(&core);
    let by_alias = only_action(core.submit_action(&surface("f"), &component("go"), None));
    assert_eq!(
        (
            by_alias.name.as_str(),
            by_alias.source_component_id.as_str()
        ),
        ("book", "go")
    );
    assert_eq!(by_alias.timestamp, FixedClock::SUITE.to_iso8601());
    let named =
        only_action(core.submit_action(&surface("f"), &component("day"), Some("chooseDay")));
    assert_eq!(named.name, "chooseDay");
    for undeclared in [Some("other"), Some("")] {
        assert!(matches!(
            core.submit_action(&surface("f"), &component("go"), undeclared)
                .as_slice(),
            [RendererMessage::Error(_)]
        ));
    }
    // A component that declares no action has none to send.
    assert!(matches!(
        core.submit_action(&surface("f"), &component("mirror"), None)
            .as_slice(),
        [RendererMessage::Error(_)]
    ));
}

#[test]
fn the_context_of_an_action_is_resolved_at_the_press_and_frozen() {
    let (_renderer, core) = core_with(
        StaticCatalogue::default()
            .with("Card", ComponentSpec::new())
            .with("TextField", ComponentSpec::new().edits("value"))
            .with("Button", ComponentSpec::new()),
    );
    send(
        &core,
        &json!({"createSurface": {
        "surfaceId": "contact", "catalogId": "c",
        "dataModel": {"contact": {"email": "a@example.com", "subscribe": false}},
        "components": [
            {"id": "root", "component": "Card", "children": ["email", "send"]},
            {"id": "email", "component": "TextField", "value": {"@path": "/contact/email"}},
            {"id": "send", "component": "Button", "action": {"event": {
                "name": "submit",
                "context": {
                    "formId": "contact",
                    "email": {"@path": "/contact/email"},
                    "subscribed": {"@path": "/contact/subscribe"},
                    "when": {"@call": "formatDate", "args": {"value": "now"}},
                    "nested": {"list": [{"@path": "/contact/email"}]}
                },
                "userMessage": {"@path": "/contact/email"}
            }}}
        ]}}),
    );
    core.edit_input(
        &surface("contact"),
        &component("email"),
        text("b@example.com"),
    );
    let first = only_action(core.submit_action(&surface("contact"), &component("send"), None));
    assert_eq!(
        first.context,
        json!({
            "formId": "contact",
            "email": "b@example.com",
            "subscribed": false,
            "when": null,
            "nested": {"list": ["b@example.com"]}
        })
    );
    assert_eq!(first.user_message.as_deref(), Some("b@example.com"));
    assert_eq!(
        first.metadata, None,
        "the surface did not ask for its data model"
    );

    // The first action is a snapshot: later edits do not reach it.
    core.edit_input(
        &surface("contact"),
        &component("email"),
        text("c@example.com"),
    );
    let second = only_action(core.submit_action(&surface("contact"), &component("send"), None));
    assert_eq!(first.context["email"], json!("b@example.com"));
    assert_eq!(second.context["email"], json!("c@example.com"));
}

#[test]
fn send_data_model_attaches_the_data_model_as_metadata() {
    let (_renderer, core) = core();
    send(
        &core,
        &json!({"createSurface": {
        "surfaceId": "s", "catalogId": "c", "sendDataModel": true,
        "dataModel": {"a": 1},
        "components": [
            {"id": "root", "component": "button", "label": "Go", "actionId": "go"}
        ]}}),
    );
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "quiet", "catalogId": "c", "dataModel": {"b": 2}}}),
    );
    let action = only_action(core.submit_action(&surface("s"), &component("root"), None));
    assert_eq!(
        action.metadata,
        Some(json!({"a2uiRendererDataModel": {"version": "1.0", "surfaces": {"s": {"a": 1}}}}))
    );
    send(
        &core,
        &json!({"updateDataModel": {"surfaceId": "s", "path": "/a", "value": 5}}),
    );
    let action = only_action(core.submit_action(&surface("s"), &component("root"), None));
    assert_eq!(
        action.metadata.unwrap()["a2uiRendererDataModel"]["surfaces"]["s"],
        json!({"a": 5}),
        "the model as it is at the press"
    );
}

#[test]
fn the_specifications_contact_form_resolves_against_an_open_catalogue() {
    let (renderer, core) = core_with(
        [
            "Card",
            "Column",
            "Row",
            "Icon",
            "Text",
            "Divider",
            "ChoicePicker",
        ]
        .into_iter()
        .fold(StaticCatalogue::default(), |catalogue, kind| {
            catalogue.with(kind, ComponentSpec::new())
        })
        .with("TextField", ComponentSpec::new().edits("value"))
        .with("CheckBox", ComponentSpec::new().edits("value"))
        .with("Button", ComponentSpec::new()),
    );
    for message in golden::messages("contact_form") {
        assert!(core.receive(&message).is_empty());
    }
    let first = node(&renderer, "contact_form_1", "first_name_field");
    assert_eq!(first.status, NodeStatus::Ok);
    assert_eq!(
        first.props["value"],
        text("John"),
        "the last message filled the model"
    );
    assert_eq!(
        node(&renderer, "contact_form_1", "newsletter_checkbox").props["value"],
        Value::Bool(true)
    );
    assert_eq!(
        node(&renderer, "contact_form_1", "root").child_ids,
        [component("form_container")],
        "`child` is a child id"
    );
    // The model arrived after the components: two patches, the second only the bound nodes.
    let last = renderer.patches().pop().expect("a patch");
    assert_eq!(
        upserted(&last),
        [
            "email_field",
            "first_name_field",
            "last_name_field",
            "newsletter_checkbox",
            "phone_field",
            "pref_picker"
        ]
    );
    let action = only_action(core.submit_action(
        &surface("contact_form_1"),
        &component("submit_button"),
        None,
    ));
    assert_eq!(action.name, "submitContactForm");
    assert_eq!(action.context["isNewsletterSubscribed"], json!(true));
    assert_eq!(
        action.context["rendererTime"],
        json!(null),
        "functions are not evaluated"
    );
}

#[test]
fn the_data_model_of_a_surface_arriving_in_pieces_fills_a_bound_input() {
    let (renderer, core) = core();
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "s", "catalogId": "c"}}),
    );
    send(
        &core,
        &json!({"updateComponents": {"surfaceId": "s", "components": [
            {"id": "root", "component": "input", "label": "L", "value": {"@path": "/v"}}
        ]}}),
    );
    assert_eq!(node(&renderer, "s", "root").props["value"], Value::Null);
    send(
        &core,
        &json!({"updateDataModel": {"surfaceId": "s", "path": "/v", "value": "set"}}),
    );
    assert_eq!(node(&renderer, "s", "root").props["value"], text("set"));
}

#[test]
fn the_refusals_name_the_part_that_failed() {
    let (_renderer, core) = core();
    let sent = try_send(
        &core,
        &json!({"createSurface": {"surfaceId": "", "catalogId": "c"}}),
    );
    assert!(
        matches!(sent.as_slice(), [RendererMessage::Error(error)] if error.code == "VALIDATION_FAILED")
    );
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "s", "catalogId": "c"}}),
    );
    let sent = try_send(
        &core,
        &json!({"createSurface": {"surfaceId": "s", "catalogId": "c"}}),
    );
    assert!(
        matches!(sent.as_slice(), [RendererMessage::Error(error)] if error.code == "INTEGRITY_ERROR")
    );
    let sent = try_send(
        &core,
        &json!({"updateDataModel": {"surfaceId": "s", "path": "no-slash", "value": 1}}),
    );
    assert!(matches!(sent.as_slice(), [RendererMessage::Error(error)] if error.path == "no-slash"));
}

#[test]
fn the_patch_a_core_sends_reads_back_from_its_json() {
    let (renderer, core) = core();
    form(&core);
    for patch in renderer.patches() {
        let json = serde_json::to_string(&patch).unwrap();
        let back: ViewPatch = serde_json::from_str(&json).unwrap();
        assert_eq!(back, patch);
    }
    let map: BTreeMap<String, Value> = node(&renderer, "f", "day").props;
    assert!(map.contains_key("options"));
}

#[test]
fn the_port_report_answers_with_what_the_person_chose_and_typed() {
    let (renderer, core) = core();
    for message in golden::messages("port_report") {
        assert!(core.receive(&message).is_empty());
    }
    let id = surface("port_report");
    assert!(
        core.edit_input(&id, &component("containers"), text("6"))
            .is_empty()
    );
    assert!(
        core.edit_input(&id, &component("day"), text("tue-18"))
            .is_empty()
    );
    let action = only_action(core.submit_action(&id, &component("book"), None));
    assert_eq!(action.name, "bookSlot");
    assert_eq!(action.context, json!({"containers": "6", "day": "tue-18"}));
    // Neither the edits nor the press changed anything the renderer shows.
    assert_eq!(renderer.patches().len(), 2);
}

// ---- review fixes ----

/// The data model the core would send with an action, read through `sendDataModel`.
fn model_of(core: &impl Inbound, surface_id: &str, button: &str) -> serde_json::Value {
    let action = only_action(core.submit_action(&surface(surface_id), &component(button), None));
    action.metadata.expect("the surface sends its data model")["a2uiRendererDataModel"]["surfaces"]
        [surface_id]
        .clone()
}

#[test]
fn an_edit_on_a_bad_binding_or_a_node_that_is_not_ok_is_refused_and_writes_nothing() {
    let (_renderer, core) = core();
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "b", "catalogId": "c", "sendDataModel": true,
        "dataModel": {"name": "Ada", "other": 1},
        "components": [
            {"id": "root", "component": "card", "title": "T",
             "children": ["empty", "slash", "number", "null", "nolabel", "good", "go"]},
            {"id": "empty", "component": "input", "label": "E", "value": {"@path": ""}},
            {"id": "slash", "component": "input", "label": "S", "value": {"@path": "/"}},
            {"id": "number", "component": "input", "label": "N", "value": {"@path": 5}},
            {"id": "null", "component": "input", "label": "Z", "value": {"@path": null}},
            {"id": "nolabel", "component": "input", "value": {"@path": "/name"}},
            {"id": "good", "component": "input", "label": "G", "value": {"@path": "/name"}},
            {"id": "go", "component": "button", "label": "Go", "actionId": "book"}
        ]}}),
    );
    let before = model_of(&core, "b", "go");
    assert_eq!(before, json!({"name": "Ada", "other": 1}));
    for id in ["empty", "slash", "number", "null", "nolabel"] {
        let sent = core.edit_input(&surface("b"), &component(id), text("X"));
        assert!(
            matches!(sent.as_slice(), [RendererMessage::Error(_)]),
            "{id}: {sent:?}"
        );
        assert_eq!(model_of(&core, "b", "go"), before, "{id} changed the model");
    }
    // A binding that names something is still written.
    assert!(
        core.edit_input(&surface("b"), &component("good"), text("Grace"))
            .is_empty()
    );
    assert_eq!(model_of(&core, "b", "go")["name"], json!("Grace"));
}

/// A renderer that panics on the first patch after it is armed.
struct PanicOnce {
    inner: FakeRenderer,
    armed: std::sync::atomic::AtomicBool,
}

impl RendererSink for PanicOnce {
    fn apply(&self, patch: &ViewPatch) {
        assert!(
            !self.armed.swap(false, std::sync::atomic::Ordering::SeqCst),
            "the renderer fails once"
        );
        self.inner.apply(patch);
    }
}

fn panicking_core() -> (
    Arc<PanicOnce>,
    Engine<Arc<PanicOnce>, FixedClock, StaticCatalogue>,
) {
    let renderer = Arc::new(PanicOnce {
        inner: FakeRenderer::new(),
        armed: std::sync::atomic::AtomicBool::new(false),
    });
    let core = Engine::new(
        Arc::clone(&renderer),
        FixedClock(FixedClock::SUITE),
        StaticCatalogue::standard(),
    );
    (renderer, core)
}

fn arm(renderer: &PanicOnce) {
    renderer
        .armed
        .store(true, std::sync::atomic::Ordering::SeqCst);
}

fn swallow_panic(core: &impl Inbound, body: &serde_json::Value) {
    let mut envelope = body.clone();
    envelope["version"] = json!("1.0");
    let message: Message = serde_json::from_value(envelope).expect("a v1.0 envelope");
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| core.receive(&message)));
    assert!(outcome.is_err(), "the renderer's panic reaches the caller");
}

#[test]
fn a_panic_in_apply_leaves_the_core_consistent_and_the_next_patch_goes_out() {
    let (renderer, core) = panicking_core();
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "s", "catalogId": "c", "components": [
            {"id": "root", "component": "text", "text": "one"}]}}),
    );
    let seen = renderer.inner.patches().last().unwrap().revision;

    arm(&renderer);
    swallow_panic(
        &core,
        &json!({"updateComponents": {"surfaceId": "s", "components": [
            {"id": "root", "component": "text", "text": "two"}]}}),
    );
    assert_eq!(renderer.inner.patches().last().unwrap().revision, seen);

    // The core kept what it meant to send, so the next change is a diff against it, with a new revision.
    send(
        &core,
        &json!({"updateComponents": {"surfaceId": "s", "components": [
            {"id": "root", "component": "text", "text": "three"}]}}),
    );
    let last = renderer.inner.patches().last().unwrap().clone();
    assert!(last.revision > seen, "{} > {seen}", last.revision);
    assert_eq!(
        node(&renderer.inner, "s", "root").props["text"],
        text("three")
    );

    // A panic while a surface is created leaves the surface known to the core.
    arm(&renderer);
    swallow_panic(
        &core,
        &json!({"createSurface": {"surfaceId": "t", "catalogId": "c"}}),
    );
    send(
        &core,
        &json!({"updateComponents": {"surfaceId": "t", "components": [
            {"id": "root", "component": "text", "text": "hi"}]}}),
    );
    assert_eq!(node(&renderer.inner, "t", "root").props["text"], text("hi"));

    // And one while it is deleted: the surface is gone, and can be made again.
    arm(&renderer);
    swallow_panic(&core, &json!({"deleteSurface": {"surfaceId": "t"}}));
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "t", "catalogId": "c"}}),
    );
}

type ReentrantEngine = Engine<Arc<Reentrant>, FixedClock, StaticCatalogue>;

/// A renderer that calls the core back from `apply`, and keeps what it was told.
struct Reentrant {
    core: std::sync::Mutex<Option<Arc<ReentrantEngine>>>,
    answers: std::sync::Mutex<Vec<String>>,
}

impl RendererSink for Reentrant {
    fn apply(&self, _patch: &ViewPatch) {
        let Some(core) = self.core.lock().unwrap().clone() else {
            return;
        };
        let s = surface("s");
        let c = component("root");
        let message: Message =
            serde_json::from_value(json!({"version": "1.0", "deleteSurface": {"surfaceId": "s"}}))
                .unwrap();
        let mut answers = vec![
            core.receive(&message),
            core.edit_input(&s, &c, text("x")),
            core.submit_action(&s, &c, None),
        ];
        answers.push(match core.set_read_only(&s, true) {
            Err(error) => vec![RendererMessage::Error(error.report(s.clone(), "/"))],
            Ok(()) => Vec::new(),
        });
        let mut kept = self.answers.lock().unwrap();
        for answer in answers {
            kept.push(match answer.as_slice() {
                [RendererMessage::Error(report)] => report.message.clone(),
                other => format!("not refused: {other:?}"),
            });
        }
    }
}

#[test]
fn a_renderer_that_calls_back_from_apply_gets_an_error_not_a_hang() {
    let (done, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let renderer = Arc::new(Reentrant {
            core: std::sync::Mutex::new(None),
            answers: std::sync::Mutex::new(Vec::new()),
        });
        let core = Arc::new(Engine::new(
            Arc::clone(&renderer),
            FixedClock(FixedClock::SUITE),
            StaticCatalogue::standard(),
        ));
        *renderer.core.lock().unwrap() = Some(Arc::clone(&core));
        send(
            &core,
            &json!({"createSurface": {"surfaceId": "s", "catalogId": "c", "components": [
                {"id": "root", "component": "input", "label": "L", "value": "v"}]}}),
        );
        let answers = renderer.answers.lock().unwrap().clone();
        // Outside `apply` the core answers as before.
        let outside = core.edit_input(&surface("s"), &component("root"), text("y"));
        done.send((answers, outside.is_empty())).unwrap();
    });
    let (answers, outside_ok) = wait
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("the core did not deadlock");
    // Two patches (the empty surface, then its components), four calls each.
    assert!(!answers.is_empty());
    assert!(
        answers
            .iter()
            .all(|answer| answer.contains("inside the renderer")),
        "{answers:?}"
    );
    assert!(outside_ok);
}

#[test]
fn a_binding_that_cannot_be_resolved_in_an_action_context_is_null_for_its_own_key() {
    let (_renderer, core) = core();
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "s", "catalogId": "c",
        "dataModel": {"a": "kept"},
        "components": [
            {"id": "root", "component": "card", "title": "T", "children": ["go"]},
            {"id": "go", "component": "button", "label": "Go", "action": {"event": {
                "name": "send",
                "context": {
                    "ok": {"@path": "/a"},
                    "bad": {"@path": "relative"},
                    "list": [{"@path": "/a"}, {"@path": "nope"}],
                    "plain": 3
                }}}}
        ]}}),
    );
    let sent = core.submit_action(&surface("s"), &component("go"), None);
    let Some(RendererMessage::Action(action)) = sent.last() else {
        panic!("the action goes out last: {sent:?}");
    };
    assert_eq!(
        action.context,
        json!({"ok": "kept", "bad": null, "list": ["kept", null], "plain": 3})
    );
    let errors: Vec<_> = sent
        .iter()
        .filter_map(|message| match message {
            RendererMessage::Error(report) => Some(report),
            RendererMessage::Action(_) => None,
        })
        .collect();
    assert_eq!(errors.len(), 2, "{sent:?}");
    let paths: Vec<&str> = errors.iter().map(|report| report.path.as_str()).collect();
    assert!(paths.iter().any(|path| path.ends_with("/context/bad")));
    assert!(paths.iter().any(|path| path.ends_with("/context/list/1")));
    for report in errors {
        assert!(!report.message.contains("relative"), "no value: {report:?}");
    }
}

#[test]
fn a_shared_node_reached_deeper_than_the_cap_by_one_path_is_cut() {
    let (renderer, core) = core();
    // root names the shared node first, so it is judged shallow before the long chain reaches it.
    let mut components = vec![
        json!({"id": "root", "component": "card", "title": "T", "children": ["shared", "c1"]}),
        json!({"id": "shared", "component": "card", "title": "S", "children": ["below"]}),
        json!({"id": "below", "component": "text", "text": "b"}),
    ];
    // c_k is at depth k + 1, so c49 is at the cap (50) and the node it names is at 51.
    for level in 1..=49 {
        let children = if level < 49 {
            json!([format!("c{}", level + 1)])
        } else {
            json!(["shared"])
        };
        components.push(
            json!({"id": format!("c{level}"), "component": "card", "title": "C", "children": children}),
        );
    }
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "d", "catalogId": "c", "components": components}}),
    );
    assert_eq!(node(&renderer, "d", "c49").status, NodeStatus::Ok);
    assert_eq!(node(&renderer, "d", "shared").status, NodeStatus::Cycle);
    assert!(node(&renderer, "d", "shared").child_ids.is_empty());

    // One link shorter: the shared node is at the cap (50), and what hangs below it is past it.
    let mut components = vec![
        json!({"id": "root", "component": "card", "title": "T", "children": ["shared", "c1"]}),
        json!({"id": "shared", "component": "card", "title": "S", "children": ["below"]}),
        json!({"id": "below", "component": "text", "text": "b"}),
    ];
    for level in 1..=48 {
        let children = if level < 48 {
            json!([format!("c{}", level + 1)])
        } else {
            json!(["shared"])
        };
        components.push(
            json!({"id": format!("c{level}"), "component": "card", "title": "C", "children": children}),
        );
    }
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "e", "catalogId": "c", "components": components}}),
    );
    assert_eq!(node(&renderer, "e", "shared").status, NodeStatus::Ok);
    assert_eq!(node(&renderer, "e", "below").status, NodeStatus::Cycle);
}

#[test]
fn a_surface_made_again_after_its_entry_was_forgotten_still_never_goes_back() {
    let (renderer, core) = core();
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "first", "catalogId": "c"}}),
    );
    send(&core, &json!({"deleteSurface": {"surfaceId": "first"}}));
    let last = renderer.patches().last().unwrap().revision;
    for index in 0..100 {
        let id = format!("other{index}");
        send(
            &core,
            &json!({"createSurface": {"surfaceId": id, "catalogId": "c"}}),
        );
        send(&core, &json!({"deleteSurface": {"surfaceId": id}}));
    }
    send(
        &core,
        &json!({"createSurface": {"surfaceId": "first", "catalogId": "c"}}),
    );
    let again = renderer.patches().last().unwrap().clone();
    assert_eq!(again.surface_id, surface("first"));
    assert!(again.revision > last, "{} > {last}", again.revision);
}

# agent2ui-core

The engine: the adapter of the `Inbound` port. It reads A2UI v1.0 messages from an agent, keeps each
surface and its data model, resolves `@path` bindings, judges every component against a
`Catalogue`, and hands the renderer **minimal view patches** through a `RendererSink`. It also takes
what the person does (`edit_input`, `submit_action`) and builds the `action` itself, from its own
data model.

Part of [agent2ui](../../README.md), a Rust workspace for rendering agent-generated user
interfaces (A2UI). For agents: [README.agents.md](../../README.agents.md) has the module map.

The engine is pure: it does no I/O and starts no async runtime. Its three outbound ports are type
parameters, handed over at construction: `Engine::new(sink, clock, catalogue)`.

## Example: open, receive, patches

```rust
use std::sync::Arc;

use agent2ui_catalogue::StaticCatalogue;
use agent2ui_core::Engine;
use agent2ui_domain::view::Value;
use agent2ui_domain::{ComponentId, Message, RendererMessage, SurfaceId};
use agent2ui_ports::Inbound;
use agent2ui_testkit::{FakeRenderer, FixedClock};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The renderer is whatever draws; the testkit's fake folds patches into a view.
    let renderer = Arc::new(FakeRenderer::new());
    let engine = Engine::new(
        Arc::clone(&renderer),
        FixedClock(FixedClock::SUITE),
        StaticCatalogue::standard(),
    );

    // Open: the agent creates a surface. The renderer is told at once (revision 1, no nodes).
    let open: Message = serde_json::from_str(
        r#"{"version":"1.0","createSurface":{"surfaceId":"form","catalogId":"default",
            "dataModel":{"name":"Ada"}}}"#,
    )?;
    assert!(engine.receive(&open).is_empty());

    // Receive: the agent sends components. `@path` binds a property to the data model.
    let components: Message = serde_json::from_str(
        r#"{"version":"1.0","updateComponents":{"surfaceId":"form","components":[
            {"id":"root","component":"card","title":"Hello","children":["name","go"]},
            {"id":"name","component":"input","label":"Name","value":{"@path":"/name"}},
            {"id":"go","component":"button","label":"Send","actionId":"send"}]}}"#,
    )?;
    assert!(engine.receive(&components).is_empty());

    // Patches: the renderer got the surface, then its three nodes, resolved.
    let patches = renderer.patches();
    assert_eq!(patches.len(), 2);
    assert_eq!(patches[1].revision, 2);
    assert_eq!(patches[1].upserted.len(), 3);
    let view = renderer.view(&SurfaceId::new("form")).ok_or("the surface is drawn")?;
    assert_eq!(
        view.nodes[&ComponentId::new("name")].props["value"],
        Value::String("Ada".to_owned())
    );

    // A change of one value sends one node.
    let update: Message = serde_json::from_str(
        r#"{"version":"1.0","updateDataModel":{"surfaceId":"form","path":"/name","value":"Grace"}}"#,
    )?;
    engine.receive(&update);
    assert_eq!(renderer.patches()[2].upserted.len(), 1);

    // The person presses the button: the engine builds the action from its own data model.
    let sent = engine.submit_action(&SurfaceId::new("form"), &ComponentId::new("go"), None);
    let [RendererMessage::Action(action)] = sent.as_slice() else {
        return Err("one action".into());
    };
    assert_eq!(action.name, "send");
    assert_eq!(action.context["name"], "Grace");
    Ok(())
}
```

## Behaviour worth knowing

- **Patches are minimal.** The first patch of a surface is the whole surface; later patches hold the
  nodes that changed and the ids that are gone. Saying the same thing twice sends nothing.
- **A bad part is a node, never a dropped message.** An unknown kind is `unknown`, properties that
  do not fit are `invalid` with one sentence, and a loop or a surface nested deeper than
  `MAX_DEPTH` (50) is `cycle`.
- **No echo.** `edit_input` keeps the value and does not send it back to the component the person
  edited.
- **Revisions only grow.** A surface deleted and made again continues its numbering.
- **Re-entrance is an error, not a deadlock.** A sink that calls the engine from inside `apply`
  gets an `error` message (`A2uiError::Reentrant`).
- **One thread at a time.** The engine keeps its state in a `RefCell`, so it is `Send` and not `Sync` (ADR 0002). A host that
  shares one across threads or tasks puts its own lock around it.
- **`set_read_only`** is the host's decision, never the agent's: the person may then neither edit
  nor press, and the renderer is told with a patch.

## Public API

| Item | What |
|---|---|
| `Engine<S, C, K>` | `new(sink, clock, catalogue)`, `sink()`, `set_read_only(surface, flag)`, and the `Inbound` port |
| `MAX_DEPTH` | How deep a surface may nest (50), the root being depth 1 |

Tests: the unit tests of this crate, the golden sequences of `agent2ui-testkit` (every sequence must
fold to its expected view), and the testkit's `inbound_conformance!` suite.

Licensed under the Apache License, Version 2.0.

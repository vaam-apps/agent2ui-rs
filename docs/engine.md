# How the engine works

The engine, `Engine` in `agent2ui-core`, is the adapter of the inbound port. It turns A2UI v1.0 messages into minimal
view patches for the renderer. It sits in the middle of the hexagon: see the
[building block view](architecture/05-building-block-view.md).

## How a patch is made

The engine keeps every surface and the view the renderer last saw. After each change it resolves the surface (bindings,
checks, loops), diffs it against that view and sends only what changed.

```mermaid
sequenceDiagram
  participant A as Agent
  participant E as Engine
  participant R as Renderer
  participant P as Person
  A->>E: createSurface (components, data model)
  E->>R: patch 1: the whole surface
  A->>E: updateDataModel /name
  E->>R: patch 2: only the nodes bound to /name
  P->>E: edit_input(name, "Grace")
  E-->>R: patch 3: other nodes bound to /name (not the input itself)
  P->>E: submit_action(go)
  E->>A: action, with a context resolved now
  A->>E: deleteSurface
  E->>R: patch 4: deleted
```

A surface moves through these states. A refused message changes nothing and comes back as an `error`. A `createSurface`
that carries its components and data model inline goes straight to `Drawn` in one patch (the diagram shows the common
path, where they arrive after it).

```mermaid
stateDiagram-v2
  [*] --> Announced: createSurface (patch, revision n+1)
  Announced --> Drawn: updateComponents
  Drawn --> Drawn: updateComponents, updateDataModel,<br/>edit_input (a patch only if a node changed)
  Drawn --> ReadOnly: host sets read-only
  ReadOnly --> Drawn: host clears it
  Drawn --> Deleted: deleteSurface (patch, deleted)
  ReadOnly --> Deleted: deleteSurface
  Deleted --> Announced: createSurface again (revisions continue)
  Deleted --> [*]
```

Each node of a patch carries a status: `ok`, `unknown` (the catalogue does not name the kind), `invalid` (with one
sentence) or `cycle` (a loop, or nested deeper than 50). A bad part is a node, never a dropped message.

## What is built

The engine works and is tested.

| Part | State |
|---|---|
| A2UI v1.0 `createSurface`, `updateComponents`, `updateDataModel`, `deleteSurface` | Built and tested, against the golden sequences |
| Bindings (`@path`), JSON Pointer data model, loops and depth cap | Built and tested |
| Edits and presses (`edit_input`, `submit_action`), read-only surfaces | Built and tested |
| `sendDataModel` metadata on an action | Built; its key and shape follow v0.9's client data model and are *unverified* against v1.0 |
| Function calls (`@call`, `callRendererFunction`, `agentFunctionResponse`) | Not built: a call is `null` in an action context and makes a component `invalid` elsewhere |
| A transport (A2A, MCP) or a renderer | Not in this repository: they implement the ports |
| Publication to crates.io | Not done |

## Limits and gotchas

- An edit is not echoed to the component edited, and the agent's value wins over the person's edit.
- A call from inside the sink's `apply` is refused as `A2uiError::Reentrant`.
- The engine is `Send` and not `Sync`: drive it from one thread at a time (ADR 0002).

## Related

- arc42: [building block view](architecture/05-building-block-view.md), [glossary](architecture/12-glossary.md).
- The worked example: [agent2ui-core README](../crates/agent2ui-core/README.md).
- The invariants agents check: [README.agents.md](../README.agents.md).

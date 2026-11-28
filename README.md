# agent2ui-rs

A Rust workspace for rendering agent-generated user interfaces (A2UI): a pure core that turns A2UI v1.0 messages into
resolved view patches, behind ports and adapters.

For agents: [README.agents.md](README.agents.md) and [AGENTS.md](AGENTS.md).

## Why

An agent describes a screen in messages; an app has to draw it and send back what the person types and does. The
rules of that exchange should not depend on any one renderer, transport or clock. So the core knows only the
protocol, and everything it touches sits behind a trait.

## The shape

```mermaid
flowchart LR
  Agent([Agent]) -->|messages| In[Inbound port]
  Person([Person]) -->|edits, actions| In
  subgraph Hexagon
    In --> Core[agent2ui-core<br/>engine]
    Core --> Domain[agent2ui-domain<br/>types and protocol]
  end
  Core --> Sink[RendererSink port]
  Core --> Clock[Clock port]
  Core --> Cat[Catalogue port]
  Sink --> Renderer([The app's renderer])
  Cat --> Catalogue[agent2ui-catalogue]
  Clock --> System[agent2ui-clock]
```

The ports are traits in `agent2ui-ports`; `agent2ui-testkit` holds a conformance suite for each, so every adapter is
held to the same contract.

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

## Crates

| Crate | Role |
|---|---|
| `agent2ui-domain` | Pure types: A2UI v1.0 messages, the view and patch protocol, errors |
| `agent2ui-ports` | The traits: inbound, renderer sink, clock, catalogue |
| `agent2ui-testkit` | Conformance suites, fakes and golden fixtures |
| `agent2ui-core` | The engine, the adapter of the inbound port; start with its README for a worked example |
| `agent2ui-catalogue` | The default adapter of the catalogue port, with a standard set of kinds |
| `agent2ui-clock` | The adapter of the clock port that reads the system clock |

## Status

The engine works and is tested. No release has been cut and the crates are `publish = false`; use them as git
dependencies.

| Part | State |
|---|---|
| A2UI v1.0 `createSurface`, `updateComponents`, `updateDataModel`, `deleteSurface` | Built and tested, against the golden sequences |
| Bindings (`@path`), JSON Pointer data model, loops and depth cap | Built and tested |
| Edits and presses (`edit_input`, `submit_action`), read-only surfaces | Built and tested |
| `sendDataModel` metadata on an action | Built; its key and shape follow v0.9's client data model and are *unverified* against v1.0 |
| Function calls (`@call`, `callRendererFunction`, `agentFunctionResponse`) | Not built: a call is `null` in an action context and makes a component `invalid` elsewhere |
| A transport (A2A, MCP) or a renderer | Not in this repository: they implement the ports |
| Publication to crates.io | Not done |

## Users

- [another-app](https://github.com/skyengpro/another-app): the first user. Its desktop library builds `Engine` with `StaticCatalogue::standard()` and `SystemClock`, pinned by git rev.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). To report a vulnerability, see [SECURITY.md](SECURITY.md).

## Licence

Apache License, Version 2.0 ([LICENSE](LICENSE)).

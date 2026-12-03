# Building block view

The workspace is a hexagon. The core knows only the protocol; everything it touches sits behind a trait.

## Level 1: the crates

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

| Crate | Role |
|---|---|
| `agent2ui-domain` | Pure types: A2UI v1.0 messages, the view and patch protocol, errors |
| `agent2ui-ports` | The traits: inbound, renderer sink, clock, catalogue |
| `agent2ui-testkit` | Conformance suites, fakes and golden fixtures |
| `agent2ui-core` | The engine, the adapter of the inbound port; start with its README for a worked example |
| `agent2ui-catalogue` | The default adapter of the catalogue port, with a standard set of kinds |
| `agent2ui-clock` | The adapter of the clock port that reads the system clock |

The dependencies point inward: adapters and the core depend on the ports, and the domain depends on nothing of the
workspace. The full module map, with each crate's dependencies and files, is in
[README.agents.md](../../README.agents.md).

## Level 2: inside agent2ui-core

| Part | File | Holds |
|---|---|---|
| The engine | `crates/agent2ui-core/src/engine.rs` | Surfaces, revisions, the `RefCell` of the state, the re-entrancy guard, edits and presses |
| The resolver | `crates/agent2ui-core/src/resolve.rs` | Bindings, checks, loop and depth cuts, `MAX_DEPTH` |

How they work together: [the engine](../engine.md).

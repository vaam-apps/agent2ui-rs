# agent2ui-rs

A Rust workspace for rendering agent-generated user interfaces (A2UI): a pure core that turns A2UI messages into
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
```

The ports are traits in `agent2ui-ports`; `agent2ui-testkit` holds a conformance suite for each, so every adapter is
held to the same contract.

## Crates

| Crate | Role |
|---|---|
| `agent2ui-domain` | Pure types: messages, the view and patch protocol |
| `agent2ui-ports` | The traits: inbound, renderer sink, clock, catalogue |
| `agent2ui-testkit` | Conformance suites and fixtures |
| `agent2ui-core` | The engine, the adapter of the inbound port |
| `agent2ui-catalogue` | The default adapter of the catalogue port |

## Status

Bootstrapping; the core lands next. Today the crates compile and carry unit tests for what they declare, nothing more.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). To report a vulnerability, see [SECURITY.md](SECURITY.md).

## Licence

Apache License, Version 2.0 ([LICENSE](LICENSE)).

# agent2ui-ports

The traits the core and its adapters meet at. A port is a trait here and nothing else; every one has `&self` methods and is synchronous. `RendererSink`, `Clock` and `Catalogue` are `Send + Sync`; `Inbound` is `Send` only, because the engine keeps its state in a `RefCell` with no lock (ADR 0002).

Part of [agent2ui](../../README.md), a Rust workspace for rendering agent-generated user
interfaces (A2UI). For agents: [README.agents.md](../../README.agents.md) has the module map.

## Public API

| Port | Direction | Methods |
|---|---|---|
| `Inbound` | driving | `receive(&Message)`, `receive_all(&[Message])`, `receive_owned(Message)`, `receive_all_owned(Vec<Message>)` (default: borrow; the engine moves instead of cloning), `edit_input(surface, component, Value)`, `submit_action(surface, component, Option<&str>)`; each returns the `RendererMessage`s to send back to the agent, and a refusal is one of them |
| `RendererSink` | driven | `apply(&ViewPatch)`; must not call back into the engine |
| `Clock` | driven | `now() -> Timestamp` |
| `Catalogue` | driven | `spec(kind) -> Option<&ComponentSpec>` |

Each trait has an impl for `Arc<T>`, so a host keeps a handle to the sink it gave the engine. `Inbound` has it only when `T` is also `Sync`. The conformance suites are in
[`agent2ui-testkit`](../agent2ui-testkit/README.md); each states the contract of its port in the
trait's doc comment.

Licensed under the Apache License, Version 2.0.

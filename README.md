# agent2ui-rs

A Rust workspace for rendering agent-generated user interfaces (A2UI): a pure core that turns A2UI v1.0 messages into
resolved view patches, behind ports and adapters.

For agents: [README.agents.md](README.agents.md) and [AGENTS.md](AGENTS.md).

## Install

No release has been cut and the crates are `publish = false`; use them as git dependencies, pinned by commit:

```toml
[dependencies]
agent2ui-core = { git = "https://github.com/vaam-apps/agent2ui-rs", rev = "<commit>" }
agent2ui-catalogue = { git = "https://github.com/vaam-apps/agent2ui-rs", rev = "<commit>" }
agent2ui-clock = { git = "https://github.com/vaam-apps/agent2ui-rs", rev = "<commit>" }
```

## Use it

Build the engine with a renderer sink, a clock and a catalogue, then hand it the agent's messages:

```rust
use agent2ui_catalogue::StaticCatalogue;
use agent2ui_clock::SystemClock;
use agent2ui_core::Engine;
use agent2ui_ports::Inbound;

let engine = Engine::new(my_sink, SystemClock, StaticCatalogue::standard());
let replies = engine.receive(&message); // patches go to my_sink; replies go back to the agent
```

The [agent2ui-core README](crates/agent2ui-core/README.md) has a worked example that runs as a test.

## How it works

- [Architecture](docs/architecture/README.md): goals, context, building blocks, decisions, glossary.
- [The engine](docs/engine.md): how a message becomes a patch, and what is built.
- [Add an adapter](docs/add-an-adapter.md): implement a port in a crate of its own.
- [Skills](docs/skills.md): which agent skill to load for which task.
- [Roadmap](ROADMAP.md): what is left to do.

## Contributing · Security · License

See [CONTRIBUTING.md](CONTRIBUTING.md). To report a vulnerability, see [SECURITY.md](SECURITY.md).
Apache License, Version 2.0 ([LICENSE](LICENSE)).

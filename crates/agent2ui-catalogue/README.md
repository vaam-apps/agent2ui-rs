# agent2ui-catalogue

The default adapter of the catalogue port: a static catalogue of component kinds and their rules.

Part of [agent2ui](../../README.md), a Rust workspace for rendering agent-generated user
interfaces (A2UI). For agents: [README.agents.md](../../README.agents.md) has the module map.

## Public API

| Item | What |
|---|---|
| `StaticCatalogue::new(kinds)`, `.with(kind, spec)`, `default()` | A catalogue of exactly the kinds it was built with; `default()` names none, so every component is `unknown` |
| `StaticCatalogue::standard()` | `text`, `card`, `stat`, `table`, `barChart`, `choices`, `input`, `button`, `sources`, `earlierVersion`, with their required properties; `input` edits `value`, `choices` edits `selectedId`; a `table` cell that is a number or a flag becomes text, and a ragged row is `invalid` |

Kinds are case sensitive. The catalogue judges data; the widgets are the renderer's.

Tests: the rules of its kinds, the table check, and `catalogue_conformance` from the testkit.

Licensed under the Apache License, Version 2.0.

# agent2ui-testkit

Conformance suites, fakes and the golden A2UI v1.0 fixtures for the ports. A dev-dependency: an adapter of a port calls the suite of that port in its own tests.

Part of [agent2ui](../../README.md), a Rust workspace for rendering agent-generated user
interfaces (A2UI). For agents: [README.agents.md](../../README.agents.md) has the module map.

## Public API

| Item | What |
|---|---|
| `inbound_conformance!` and `run_conformance` | The suite of the `Inbound` port (`make` returns a `Box<dyn Inbound>`): every golden sequence must leave the renderer holding the expected surface, revisions grow by one, edits and presses come back as the declared `action`, and bad versions, unknown surfaces, duplicates and relative paths are refused |
| `MemoryInbound` | A deliberately naive in-memory `Inbound` (no binding resolved, every patch the whole surface); it proves the port can be implemented and gives the suite something that passes |
| `FakeRenderer`, `RenderCall` | A `RendererSink` that folds patches into a `View` per surface and records every call and patch |
| `sink_conformance`, `clock_conformance`, `catalogue_conformance` | The suites of the other three ports |
| `FixedClock` | A clock that always says the same time; `FixedClock::SUITE` is `2026-02-02T15:17:00Z` |
| `Cell` (private) | The fakes' state: a `tokio::sync::watch` channel used as a cell, so no `std` lock (ADR 0002); only tokio's `sync` feature |
| `golden` | The folder of the fixtures and readers for them |

## Fixtures

`fixtures/v1_0/<name>.json` is a golden message sequence. For the six sequences in
`golden::WITH_VIEWS`, `expected/<name>.surfaces.json` is the surface the sequence ends in (rewrite
with `UPDATE_A2UI_EXPECTED=1 cargo test -p agent2ui-testkit`) and `expected/<name>.view.json` is the
whole resolved surface as one first patch; the core's tests fold every sequence and compare it with
that file exactly. `contact_form` is the A2UI v1.0 specification's example; the other sequences were written for the
standard catalogue of `agent2ui-catalogue`. Names in them are neutral.

Licensed under the Apache License, Version 2.0.

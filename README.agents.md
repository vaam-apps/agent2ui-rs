# agent2ui-rs for agents

For people: [README.md](README.md). Rules and commands: [AGENTS.md](AGENTS.md). To add a crate: [add an adapter](docs/how-to/add-an-adapter.md). Skills: [the skills page](docs/reference/skills.md).

The engine originated in skyengpro/another-app (see `NOTICE`); no release has been cut.

## Module map

| Crate | Depends on | Holds |
|---|---|---|
| `agent2ui-domain` | `serde`, `serde_json`, `thiserror` | `protocol.rs`: `Message`/`Operation` (the four v1.0 operations), `Surface`, `Component` (open property map, `@`-prefixed envelope mixins), `DataModel` (JSON Pointer upsert, `null` removes, a list keeps its items), `UserAction`, `RendererMessage`, `SurfaceId`/`ComponentId`/`CatalogId`, `VERSION`. `view.rs`: `ViewPatch`, `Node`, `NodeStatus`, `Value` (always `f64`; whole numbers serialise as integers), `View` (`apply`, `diff`, `to_patch`). `error.rs`: `ErrorClass`, `Classify`, `A2uiError`, `ErrorReport`. `spec.rs`: `ComponentSpec`, `Check`. `time.rs`: `Timestamp`, `to_iso8601` |
| `agent2ui-ports` | domain | Traits with `&self` and synchronous: `Inbound` is `Send` only (ADR 0002), the other three `Send + Sync`: `Inbound` (`receive`, `receive_all`, `receive_owned`, `receive_all_owned`, `edit_input`, `submit_action`, returning `Vec<RendererMessage>`), `RendererSink` (`apply(&ViewPatch)`), `Clock` (`now() -> Timestamp`), `Catalogue` (`spec(kind) -> Option<&ComponentSpec>`); each also for `Arc<T>` (`Inbound` only for a `Sync` `T`) |
| `agent2ui-testkit` | domain, ports, `serde_json`, `tokio` (`sync` only) | `inbound.rs`: `FakeRenderer`, `RenderCall`, `MemoryInbound` (naive core), `golden`, `run_conformance`, `inbound_conformance!`; `lib.rs`: `FixedClock`, `clock_conformance`, `catalogue_conformance`, `sink_conformance`; `fixtures/v1_0/` |
| `agent2ui-core` | domain, ports, `serde_json` | `Engine<S, C, K>` (`engine.rs`: surfaces, revisions, the `RefCell` of the state, the re-entrancy guard, edits and presses; `resolve.rs`: bindings, checks, loop and depth cuts, `MAX_DEPTH`) |
| `agent2ui-catalogue` | domain, ports | `StaticCatalogue` (`new`, `with`, `standard`) |
| `agent2ui-clock` | domain, ports | `SystemClock`, the only reader of `SystemTime` |

The arrows point inward: adapters and the core depend on the ports; the ports bind the domain's types (the domain depends on nothing of the workspace). Dev-dependencies point at the testkit; the core's tests also use the catalogue.

## Invariants to check in every change

- `agent2ui-domain` and `agent2ui-core` use no `std::fs`, `std::net`, `std::thread`, `std::time::SystemTime` or async
  runtime. `grep -rn "tokio\|SystemTime\|std::fs\|std::net\|std::thread" crates/agent2ui-domain crates/agent2ui-core` is empty
  outside tests.
- No adapter type in a signature of `agent2ui-ports`.
- Each port has a conformance suite in `agent2ui-testkit`, and each adapter calls it in its own tests. The core calls
  `inbound_conformance!` and also folds every golden sequence and compares it with `expected/<name>.view.json` exactly
  (only the revision is normalised to 1: the file is the whole surface as one first patch, the engine sent two).
- Behaviour pinned by the core's tests, which a change must keep: patches are minimal and a repeat sends nothing; revisions
  never go back, also after a surface is forgotten (`MAX_RETIRED` = 64, then the `floor`); an edit is not echoed to the
  component edited; the agent's value wins over the person's edit; a call from inside `apply` is refused as
  `A2uiError::Reentrant`; a panic in `apply` leaves the engine consistent (the baseline moves before the sink is called);
  an action's context is resolved at the press and an unresolvable binding is `null` for its own key and reported by key,
  never by value; `@call` is not evaluated.
- The serde shape of `ViewPatch`, `Node`, `NodeStatus` and `Value` is a contract with renderers; the golden `*.view.json`
  files hold it.
- The `sendDataModel` metadata (`a2uiRendererDataModel`, `{version, surfaces}`) follows v0.9's client data model and is
  *unverified* against v1.0; keep the mark in the code and the README when you touch it.
- A new dependency is added once, in the root `[workspace.dependencies]`, and members use `{ workspace = true }`.
- Every public error implements `Classify`; `unwrap` and `expect` stay out of non-test code.
- A new crate has a `README.md`, `readme = "README.md"`, and `[lints] workspace = true`.
- Third-party facts carry *verified* (date and source) or *unverified*.

## Where tests live

Unit tests sit in a `#[cfg(test)] mod tests` at the bottom of each module; the engine's are in
`crates/agent2ui-core/src/tests.rs`. Conformance suites are functions in `agent2ui-testkit`, called by the adapters' tests.
The core's README example is a doctest (`#![doc = include_str!("../README.md")]`). There are no integration tests.

The fixtures in `crates/agent2ui-testkit/fixtures/v1_0/` were copied from the origin recorded in `NOTICE` with only strings
changed to neutral names; to change what a sequence ends in, run `UPDATE_A2UI_EXPECTED=1 cargo test -p agent2ui-testkit`
for the surfaces files and edit the `*.view.json` files by hand (they are the contract), then run the core's tests.

## CI

`.github/workflows/ci.yml` runs fmt, clippy `-D warnings`, test and doc on the toolchain of `rust-toolchain.toml`, installed explicitly, with
`persist-credentials: false` and a job timeout. A `changes` job runs first and decides which of them a change needs
(`tools/ci-changes.sh`: `rust` and `docs`). It fails open. No usable base runs both, and so does a change to `Cargo.toml`,
`Cargo.lock`, `rust-toolchain.toml`, `clippy.toml`, `deny.toml` or `.github/`.
The `docs` job runs `tools/check-docs.sh`: the context budget of the agent guide, and the prose check on the Markdown pages a change touches.
Actions are pinned by commit SHA (*verified 2026-11-28* with `git ls-remote --tags`: `actions/checkout` v7.0.1,
`Swatinem/rust-cache` v2.9.3, the dereferenced commit of the tag); `actionlint` is clean.

## Follow-ups

- release-please (versions from Conventional Commits) is not set up; it needs a GitHub App token and a decision on
  publishing, so it is left for a later change.
- The crates are `publish = false`; decide publication together with release-please.
- Each crate dir has a `LICENSE` symlink to the root file; `cargo package --list` includes it (checked with `--allow-dirty`).

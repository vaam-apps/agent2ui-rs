# agent2ui-rs for agents

For people: [README.md](README.md). Rules and commands: [AGENTS.md](AGENTS.md).

## Module map

| Crate | Depends on | Holds |
|---|---|---|
| `agent2ui-domain` | `thiserror` | `ErrorClass`, `Classify`, `DomainError`; placeholder protocol types (`Message`, `ViewPatch`, `RendererMessage`, `Value`, `SurfaceId`, `ComponentId`, `ComponentSpec`, `Timestamp`), fleshed out when the engine lands |
| `agent2ui-ports` | domain | Traits, all `Send + Sync`, `&self`, synchronous: `Inbound` (`receive`, `edit_input`, `submit_action`, returning `Vec<RendererMessage>`), `RendererSink` (`apply(&ViewPatch)`), `Clock` (`now() -> Timestamp`), `Catalogue` (`spec(kind) -> Option<&ComponentSpec>`) |
| `agent2ui-testkit` | domain, ports | `FixedClock`, `RecordingSink`, `clock_conformance`, `catalogue_conformance`, `sink_conformance` |
| `agent2ui-core` | domain, ports | `Engine<S, C>`, which forwards patches to its sink today |
| `agent2ui-catalogue` | domain, ports | `StaticCatalogue`, the default `Catalogue` adapter |

The arrows point inward: adapters and the core depend on the ports; the ports bind the domain's types (the domain depends on nothing of the workspace). Dev-dependencies point at the testkit.

## Invariants to check in every change

- `agent2ui-domain` and `agent2ui-core` use no `std::fs`, `std::net`, `std::thread`, `std::time::SystemTime` or async
  runtime. `grep -rn "tokio\|SystemTime\|std::fs\|std::net" crates/agent2ui-domain crates/agent2ui-core` is empty.
- No adapter type in a signature of `agent2ui-ports`.
- Each port has a conformance suite in `agent2ui-testkit`, and each adapter calls it in its own tests.
- A new dependency is added once, in the root `[workspace.dependencies]`, and members use `{ workspace = true }`.
- Every public error implements `Classify`; `unwrap` and `expect` stay out of non-test code.
- A new crate has a `README.md`, `readme = "README.md"`, and `[lints] workspace = true`.
- Third-party facts carry *verified* (date and source) or *unverified*.

## Add an adapter

1. Pick the port in `agent2ui-ports`; read its doc comment, which states the contract.
2. Create `crates/agent2ui-<name>` with the manifest of an existing adapter (`agent2ui-catalogue`): workspace package
   fields, `[lints] workspace = true`, `publish = false` until the first release.
3. Add the crate to the root `[workspace.dependencies]` as a path dependency.
4. Implement the trait; call the port's suite from `agent2ui-testkit` in a unit test.
5. Write the crate's `README.md`, add a row to the tables here and in `AGENTS.md`.

## Where tests live

Unit tests sit in a `#[cfg(test)] mod tests` at the bottom of each `lib.rs`. Conformance suites are functions in
`agent2ui-testkit`, called by the adapters' tests. There are no integration tests yet.

## CI

`.github/workflows/ci.yml` runs fmt, clippy `-D warnings`, test and doc on the toolchain of `rust-toolchain.toml`, installed explicitly, with
`persist-credentials: false` and a job timeout.
Actions are pinned by commit SHA (*verified 2026-11-28* with `git ls-remote --tags`: `actions/checkout` v7.0.1,
`Swatinem/rust-cache` v2.9.3, the dereferenced commit of the tag); `actionlint` is clean.

## Follow-ups

- release-please (versions from Conventional Commits) is not set up; it needs a GitHub App token and a decision on
  publishing, so it is left for a later change.
- The crates are `publish = false` until the protocol types land.
- Each crate dir has a `LICENSE` symlink to the root file; `cargo package --list` includes it (checked with `--allow-dirty`).

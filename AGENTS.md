# Agent guide: agent2ui-rs

`CLAUDE.md` is a symlink to this file. Edit `AGENTS.md` only. People start at [README.md](README.md); the detailed
module map and the checks are in [README.agents.md](README.agents.md).

## What this is

A Rust workspace for rendering agent-generated user interfaces (A2UI): a pure core that turns A2UI v1.0 agent
messages into resolved view patches, behind ports and adapters. **Status:** the engine is built and tested (the golden
sequences, the conformance suite, the core's own tests); it originated in skyengpro/another-app (see `NOTICE`). No
release has been cut. What is not built (function calls, any transport or renderer) is listed in the README's status
table.

## Layout

| Path | What |
|---|---|
| `crates/agent2ui-domain` | Pure types: A2UI v1.0 messages, the view and patch protocol, the error classes |
| `crates/agent2ui-ports` | The traits: `Inbound`, `RendererSink`, `Clock`, `Catalogue` |
| `crates/agent2ui-testkit` | Conformance suites for the ports, fakes, and the golden fixtures |
| `crates/agent2ui-core` | The engine, the adapter of the inbound port |
| `crates/agent2ui-catalogue` | The default adapter of the catalogue port, with the standard kinds |
| `crates/agent2ui-clock` | The system-clock adapter of the clock port |
| `.agents/skills/` | Skills; `.claude/skills/` holds symlinks to them (opencode and codex read `.agents/skills/`) |

## Rules

1. **Hexagonal.** A port is a trait in `agent2ui-ports`, with a conformance suite in `agent2ui-testkit`. An adapter is
   its own crate. No implementation type appears in a port's signature. Binaries and apps only compose.
2. **The core is pure.** `agent2ui-domain` and `agent2ui-core` do no I/O and start no async runtime; time comes from the
   `Clock` port.
3. **Errors carry a class** (`agent2ui_domain::Classify`): callers decide from the class, never from the variant, and
   an error never holds the value it refused. `thiserror` in libraries, `anyhow` in binaries.
4. **Versions live in the root `Cargo.toml`.** Members say `x = { workspace = true }`, inherit package fields with
   `.workspace = true` and set `[lints] workspace = true`. `unsafe` is forbidden; `unwrap` and `expect` warn.
5. **Every crate has a `README.md`** (and `readme = "README.md"`); update it with any change to the crate's public API.
6. **Mark third-party facts** *verified* (date and source) or *unverified*.
7. **This repository is public.** Nothing about a product, a market, a customer or a country goes in it.

## Commands

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps --locked
```

The toolchain is pinned in `rust-toolchain.toml`. Commits are Conventional Commits (`feat(core): ...`, `fix`, `docs`,
`build`, `ci`, `test`, `chore`); the type and description are the release notes.

## Skills

Installed with the skills CLI and pinned in `skills-lock.json`. Update them with `npx skills update`, never by
hand-editing their files.

| When you are… | Use |
|---|---|
| Not sure which Rust skill applies | `rust-router` (dispatches to `m01`…`m15`) |
| Fighting the borrow checker | `m01-ownership`, `m02-resource`, `m03-mutability` |
| Designing types and traits | `m04-zero-cost`, `m05-type-driven`, `m09-domain`; `api-and-interface-design` for a port |
| Errors | `m06-error-handling`, `m13-domain-error` |
| Concurrency, lifecycles | `m07-concurrency`, `m12-lifecycle` |
| Performance, crates, features | `m10-performance`, `m11-ecosystem`, `rust-learner` (versions) |
| Style, lints, anti-patterns | `coding-guidelines`, `rust-skills`, `m15-anti-pattern` |
| Implementing | `incremental-implementation`, `test-driven-development` |
| Before a pull request | `code-review-and-quality` |
| Recording a decision | `documentation-and-adrs` |

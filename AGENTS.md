# Agent guide: agent2ui-rs

`CLAUDE.md` is a symlink to this file. Edit `AGENTS.md` only. People start at [README.md](README.md); the module map,
the invariants and the checks are in [README.agents.md](README.agents.md).

## What this is

A Rust workspace for rendering agent-generated user interfaces (A2UI). A pure core turns A2UI v1.0 agent
messages into resolved view patches, behind ports and adapters. The status is in [docs/engine.md](docs/engine.md); the architecture in [docs/architecture/](docs/architecture/README.md).

## How we work

This repository follows AA-SSDLC. Load the `aa-ssdlc` skill before any change. It holds the
gates, the risk tiers and the documentation rules. Install or update the skills with
`npx skills add vaam-apps/aa-ssdlc`, pinned in `skills-lock.json`.

Rules of this repository that override the skills:

- This file's *Rules* win over every skill.
- Docs: `README.md` is for people and `README.agents.md` for agents; `aa-diataxis` pages add to them, never replace them.
- Public repository (Rule 7): a change record, KPI or threat note names no product, market, customer or country.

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
8. **Only `tokio::sync`** (ADR 0002): `clippy.toml` refuses `std` locks. The pure crates take no tokio.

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

Which skill to load, and how they are installed and pinned: [docs/skills.md](docs/skills.md).

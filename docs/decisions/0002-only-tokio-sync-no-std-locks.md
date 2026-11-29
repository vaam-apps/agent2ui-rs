---
status: accepted
date: 2026-11-29
decision-makers: the repository owner, stephane-segning
---

# Only `tokio::sync`: no lock, once-cell or channel of `std` anywhere, and no tokio in the pure crates

2026-11-29 accepted by the repository owner, `stephane-segning`. Made by the owner's rule, quoted below.

**Decision:** no `std::sync` synchronisation primitive anywhere in the workspace. The two pure crates (`agent2ui-domain`,
`agent2ui-core`) take no tokio either. So the engine holds its state in a `RefCell`. The inbound port is no longer
`Sync`. The fakes in `agent2ui-testkit` use a `tokio::sync::watch` channel as a cell.

## Context and Problem Statement

The owner, 2026-11-29: *"Ensure no backend uses std's sync:* too. Only tokio"* and, asked about code with no `await`,
*"Everything, no exceptions"*. The owner had the same rule applied the same day to the orchestration layer of the same family
([its ADR 0115](https://github.com/vymalo/another-agentic-system/pull/765)).

The workspace used `std::sync` in these places (*verified 2026-11-29 at `347d8a1`*, by
`git grep -nE 'std::sync::(Mutex|mpsc)|PoisonError'`):

| Kind | Where |
|---|---|
| Production state behind a `Mutex` | `Engine` in `agent2ui-core`: the surfaces, held while the sink is called |
| Fakes behind a `Mutex` | `FakeRenderer` (three) and `MemoryInbound` (one) in `agent2ui-testkit` |
| Test fakes | the re-entrancy test of `agent2ui-core`: two `Mutex`es and an `mpsc` channel with a spawned thread |

Rule 2 says `agent2ui-domain` and `agent2ui-core` start no async runtime and do no I/O. The engine is synchronous and
`Send + Sync`, and the old `Inbound` port required `Sync`. A `Sync` engine with `&self` methods cannot hold mutable state
without a lock, so the rule and the port could not both stay.

## Decision Outcome

| Choice | Why |
|---|---|
| **`Engine` keeps its state in a `std::cell::RefCell`.** `Inbound` is `Send`, not `Send + Sync`. | The only lock-free way to keep `&self` methods and mutable state. The core takes no tokio. |
| **A re-entrant call is still refused.** The thread-local `IN_APPLY` flag stays, and the borrow is taken with `try_borrow_mut`: a call that finds the state borrowed (from the sink, the clock or the catalogue) answers `A2uiError::Reentrant`, never a panic. | The contract of the sink port does not change. |
| **`FakeRenderer` is a `RendererSink`, which stays `Send + Sync`.** Its state is a private `Cell` over `tokio::sync::watch`; `agent2ui-testkit` depends on tokio's `sync` feature alone. | A sink is handed to the engine and kept by the host as an `Arc`, so it must be `Sync`. The testkit has no purity rule. |
| **`MemoryInbound` uses a `RefCell`**, as the engine does. | It implements `Inbound`, which is `Send` only. |
| **`run_conformance` takes `make` returning `Box<dyn Inbound>`**, not `Arc<dyn Inbound>`. | An `Arc` of a type that is not `Sync` is refused by `clippy::arc_with_non_send_sync`. |
| **`impl Inbound for Arc<T>` needs `T: Sync`.** | `Arc<T>` is `Send` only when `T` is `Send + Sync`. |
| **`clippy.toml` refuses every `std` lock, once-cell, channel, `parking_lot`, `once_cell::sync`, `lazy_static` and tokio's `blocking_*` methods.** | The build says no, with a reason that points here. *Proven once, 2026-11-29*: a scratch file raised the `disallowed` errors and was removed. |

`Arc` and atomics stay.

## Consequences

- **Breaking, public API.** `agent2ui_ports::Inbound` loses `Sync`. A host that shared one engine across threads now wraps
  it in its own lock, such as a `tokio::sync::Mutex`. `Arc<T>: Inbound` needs `T: Sync`. `Engine` is `Send` and not `Sync`.
  `agent2ui_testkit::run_conformance` and `inbound_conformance!` take a `make` that returns `Box<dyn Inbound>`.
  The commit is `refactor!`, and release notes say so.
- A panic in a sink no longer poisons anything. The `RefCell` borrow ends when the panic unwinds, and the existing test
  that the core stays consistent after a panic still passes.
- The re-entrancy test no longer needs a thread and a timeout: a call back cannot hang. Its renderer reaches the engine
  through a thread-local, because a `Sync` sink cannot hold a `!Sync` engine.
- The core's tests link tokio's `sync` feature through the testkit. No source of `agent2ui-domain` or `agent2ui-core` names
  tokio, and neither crate depends on it: the grep in `README.agents.md` stays empty.
- Not covered: locks that third-party crates use inside themselves, and the vendored skills.

## Considered Options

| Option | Why not |
|---|---|
| A `tokio::sync::Mutex` in the engine | Breaks rule 2: the core would depend on tokio. Without `blocking_lock` it also cannot wait for a contended lock from synchronous code. |
| A spin loop on `try_lock` | A hand-made lock. |
| `unsafe` interior mutability | `unsafe` is forbidden in the workspace. |
| Keep `Sync` and put the lock in a new crate that wraps the engine | A larger API for a host that can wrap the engine itself. |

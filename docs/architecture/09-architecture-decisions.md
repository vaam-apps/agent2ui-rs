# Architecture decisions

The maintainers keep the architecture decision records (ADRs) of this repository in their private context repository.
This index lists them so that a reference such as "ADR 0002" in the code has a title.

| ADR | Title | Status |
|---|---|---|
| 0001 | Keep the agent guide within 400 words and move the rest to pages by mode | accepted |
| 0002 | Only `tokio::sync`, no `std` lock; the engine is `RefCell`-based and `Inbound` is `Send` only | accepted |

What ADR 0002 means in practice: `clippy.toml` refuses the `std` locks, the pure crates take no tokio, and
`agent2ui-testkit` takes only tokio's `sync` feature.

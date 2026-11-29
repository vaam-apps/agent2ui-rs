# Decisions

| ADR | Title | Status |
|---|---|---|
| [0001](0001-restructure-the-docs-by-aa-ssdlc.md) | Keep the agent guide within 400 words and move the rest to pages by mode | accepted |
| [0002](0002-only-tokio-sync-no-std-locks.md) | Only `tokio::sync`, no `std` lock; the engine is `RefCell`-based and `Inbound` is `Send` only | accepted |

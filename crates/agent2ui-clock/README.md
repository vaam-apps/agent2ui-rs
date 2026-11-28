# agent2ui-clock

The system clock: the adapter of the `Clock` port that reads the wall clock. The one place the workspace reads `SystemTime`.

Part of [agent2ui](../../README.md), a Rust workspace for rendering agent-generated user
interfaces (A2UI). For agents: [README.agents.md](../../README.agents.md) has the module map.

## Public API

`SystemClock`, a `Clock` whose `now()` is the time since the Unix epoch (the epoch itself for a
clock set before it).

Tests: `clock_conformance` from the testkit, and a plausibility check.

Licensed under the Apache License, Version 2.0.

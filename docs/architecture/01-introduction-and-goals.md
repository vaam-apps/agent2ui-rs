# Introduction and goals

agent2ui-rs is a Rust workspace for rendering agent-generated user interfaces (A2UI). A pure core turns A2UI v1.0
messages into resolved view patches, behind ports and adapters.

## Why

An agent describes a screen in messages; an app has to draw it and send back what the person types and does. The
rules of that exchange should not depend on any one renderer, transport or clock. So the core knows only the
protocol, and everything it touches sits behind a trait.

## Quality goals

| Goal | What it means here | Held by |
|---|---|---|
| A pure core | `agent2ui-domain` and `agent2ui-core` do no I/O and start no async runtime; time comes from the `Clock` port | Rule 2 of [AGENTS.md](../../AGENTS.md); the invariants in [README.agents.md](../../README.agents.md) |
| One contract per port | Each port has a conformance suite in `agent2ui-testkit`, and each adapter calls it in its own tests | Rule 1 of AGENTS.md |
| Minimal patches | Patches are minimal and a repeat sends nothing; revisions never go back | The core's tests |
| Errors a caller can act on | Every public error carries a class (`Classify`) and never holds the value it refused | Rule 3 of AGENTS.md |

## Stakeholders

| Who | Wants |
|---|---|
| An app that draws A2UI screens | Patches it can apply as they come, whatever its renderer |
| An adapter author | One trait and one conformance suite per port |
| The first user, an app of the maintainers | An engine it pins by git revision |

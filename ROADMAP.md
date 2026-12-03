# Roadmap

What is left to do in agent2ui-rs. What is built, and what is not, part by part: [the engine](docs/engine.md#what-is-built).

## Follow-ups

- release-please (versions from Conventional Commits) is not set up. It needs a GitHub App token and a decision on
  publishing, so a later change does it.
- The crates are `publish = false`; decide publication together with release-please.
- Each crate dir has a `LICENSE` symlink to the root file; `cargo package --list` includes it (checked with `--allow-dirty`).

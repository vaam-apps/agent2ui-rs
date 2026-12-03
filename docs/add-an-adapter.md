# Add an adapter

For the module map: [README.agents.md](../README.agents.md).

1. Pick the port in `agent2ui-ports`; read its doc comment, which states the contract.
2. Create `crates/agent2ui-<name>` with the manifest of an existing adapter (`agent2ui-catalogue`): workspace package
   fields, `[lints] workspace = true`, `publish = false` until the first release.
3. Add the crate to the root `[workspace.dependencies]` as a path dependency.
4. Implement the trait; call the port's suite from `agent2ui-testkit` in a unit test.
5. Write the crate's `README.md`, add a row to the crate tables in `docs/architecture/05-building-block-view.md` and `README.agents.md`.

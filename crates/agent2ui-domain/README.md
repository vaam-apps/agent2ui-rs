# agent2ui-domain

Pure types: the A2UI v1.0 messages an agent sends, the resolved view and patch protocol a renderer draws from, and the error vocabulary. No I/O, no async runtime, no dependency on another crate of the workspace.

Part of [agent2ui](../../README.md), a Rust workspace for rendering agent-generated user
interfaces (A2UI). For agents: [README.agents.md](../../README.agents.md) has the module map.

## Public API

| Item | What |
|---|---|
| `Message`, `Operation` | One v1.0 envelope: the version and exactly one of `createSurface`, `updateComponents`, `updateDataModel`, `deleteSurface` |
| `Surface`, `Component`, `DataModel` | A surface, its components (an open JSON property map: the catalogue is the renderer's) and its data model, updated by JSON Pointer with upsert semantics (`null` deletes) |
| `UserAction`, `RendererMessage`, `ErrorReport` | What goes back to the agent: an `action` or an `error` |
| `ViewPatch`, `Node`, `NodeStatus`, `view::Value`, `View` | The resolved view. A patch holds the nodes that changed; `View::apply` folds one in, `View::diff` makes one. The serde shape is the contract with a renderer: camelCase, `NodeStatus` a lowercase word or `{"invalid": reason}`, `Value` plain JSON (a whole number is written as an integer) |
| `ComponentSpec`, `Check` | The rules of one component kind: required properties, the property a person edits, a check on the resolved properties |
| `Timestamp` | Time since the Unix epoch; `to_iso8601()` is the form an `action` carries |
| `ErrorClass`, `Classify`, `A2uiError` | Callers decide from the class. An error names a kind and never the value it refused |

Tests: serde round trips of the wire shapes, data model upsert and removal inside lists, pointer
escapes, patch folding and diffing, the ISO 8601 form, and the error classes.

Licensed under the Apache License, Version 2.0.

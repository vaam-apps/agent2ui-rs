# Context and scope

agent2ui-rs is a library. It has no network code and no screen code: an app composes it with a transport and a
renderer, which implement its ports.

```mermaid
flowchart LR
  agent["Agent<br/>[External system]<br/>Describes screens in A2UI v1.0"]
  person["Person<br/>[User]<br/>Reads, types and presses"]
  subgraph app["The host app"]
    transport["Transport<br/>[A2A, MCP; not in this repository]<br/>Carries messages"]
    engine["agent2ui<br/>[Rust library]<br/>Turns messages into view patches"]
    renderer["Renderer<br/>[The app's own; not in this repository]<br/>Draws the view"]
  end
  agent -->|A2UI messages| transport
  transport -->|Message, via the inbound port| engine
  engine -->|actions and errors| transport
  transport -->|actions| agent
  engine -->|ViewPatch, via RendererSink| renderer
  person -->|edit_input, submit_action| engine
  renderer -->|shows the view| person
```

| Neighbour | What crosses the boundary | Port |
|---|---|---|
| Agent, through a transport | In: `createSurface`, `updateComponents`, `updateDataModel`, `deleteSurface`. Out: `action` and `error` messages | `Inbound` |
| The app's renderer | Out: `ViewPatch`, the nodes that changed with their status | `RendererSink` |
| The person, through the app | In: edits and presses (`edit_input`, `submit_action`) | `Inbound` |
| The system clock | In: the current time | `Clock` |
| The component catalogue | In: the spec of each component kind | `Catalogue` |

## Users

- [another-app](https://github.com/skyengpro/another-app): the first user. Its desktop library builds `Engine` with `StaticCatalogue::standard()` and `SystemClock`, pinned by git rev.

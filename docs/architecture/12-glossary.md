# Glossary

| Term | Meaning |
|---|---|
| A2UI | The protocol in which an agent describes a user interface in messages. This workspace implements v1.0 |
| Action | What the engine sends the agent when the person presses a control, with a context resolved at the press |
| Adapter | A crate that implements a port, such as `agent2ui-catalogue` or `agent2ui-clock` |
| Binding | A property written `{"@path": "/name"}`: its value comes from the data model at that JSON Pointer |
| Catalogue | The port that gives the spec of each component kind; `StaticCatalogue::standard()` is the default |
| Component | One element of a surface, with an id, a kind and a map of properties |
| Conformance suite | The tests in `agent2ui-testkit` that every adapter of a port runs, so each is held to the same contract |
| Data model | The JSON document of a surface that bindings read. `null` removes a key |
| Engine | `Engine` in `agent2ui-core`: the adapter of the inbound port |
| Golden sequence | A recorded series of messages in `crates/agent2ui-testkit/fixtures/v1_0/`, with the view it must end in |
| Node | One resolved component in a view patch, with a status: `ok`, `unknown`, `invalid` or `cycle` |
| Port | A trait in `agent2ui-ports`: `Inbound`, `RendererSink`, `Clock` or `Catalogue` |
| Read-only surface | A surface the host has set read-only |
| Renderer | The app's code that draws a view. It receives patches through the `RendererSink` port |
| Revision | The number of a surface's patch. It never goes back, also after the surface is deleted |
| Surface | One screen an agent describes, named by a `SurfaceId` |
| View patch | `ViewPatch`: what changed in a surface since the renderer's last view |

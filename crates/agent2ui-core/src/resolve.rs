//! From a surface to its resolved view: bindings, component checks, and loops.
//!
//! Everything here is a pure function of the surface, the person's unbound edits and the
//! catalogue. The core calls it after every change and diffs the answer against the last view it
//! sent.

use std::collections::{BTreeMap, BTreeSet};

use agent2ui_domain::view::{Node, NodeStatus, Value, View};
use agent2ui_domain::{Component, ComponentId, DataModel, Surface};
use agent2ui_ports::Catalogue;

/// How deep a surface may nest, the root being depth 1. A node deeper than this is drawn as a notice.
pub const MAX_DEPTH: usize = 50;

/// What a function call (`@call`) resolves to. The engine does not evaluate functions yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Calls {
    /// The value is refused, so the component that holds it is `invalid`.
    Refuse,
    /// The value is `null`, so an action still goes out when one field cannot be computed.
    Null,
}

/// Resolves the bindings in `json` against `model`: `{"@path": "/a/b"}` becomes the value there
/// (`null` when the path leads nowhere), and nested lists and maps are resolved in place. A value
/// the model holds is data and is never resolved again.
///
/// # Errors
/// One sentence, when a binding path is not a JSON Pointer, or a function call is refused.
pub(crate) fn resolve(
    json: &serde_json::Value,
    model: &DataModel,
    calls: Calls,
) -> Result<Value, String> {
    match json {
        serde_json::Value::Object(entries) => {
            if let Some(path) = entries.get("@path") {
                let path = path
                    .as_str()
                    .filter(|path| path.is_empty() || path.starts_with('/'))
                    .ok_or_else(|| "a binding path must be a JSON Pointer".to_owned())?;
                return Ok(model.get(path).map_or(Value::Null, Value::from_json));
            }
            if let Some(call) = entries.get("@call") {
                return match calls {
                    Calls::Null => Ok(Value::Null),
                    Calls::Refuse => Err(format!(
                        "the function call `{}` is not supported",
                        call.as_str().unwrap_or("?")
                    )),
                };
            }
            entries
                .iter()
                .map(|(key, value)| Ok((key.clone(), resolve(value, model, calls)?)))
                .collect::<Result<_, String>>()
                .map(Value::Map)
        }
        serde_json::Value::Array(items) => items
            .iter()
            .map(|item| resolve(item, model, calls))
            .collect::<Result<_, _>>()
            .map(Value::List),
        scalar => Ok(Value::from_json(scalar)),
    }
}

/// Like [`resolve`], but a binding that cannot be resolved becomes `null` for that one key, and
/// the rest is kept. `problems` gets the path of each such key (`a`, `a/b`, `list/0`), never a value.
pub(crate) fn resolve_lenient(
    json: &serde_json::Value,
    model: &DataModel,
    calls: Calls,
    at: &str,
    problems: &mut Vec<String>,
) -> Value {
    match json {
        serde_json::Value::Object(entries)
            if !entries.contains_key("@path") && !entries.contains_key("@call") =>
        {
            Value::Map(
                entries
                    .iter()
                    .map(|(key, value)| {
                        let at = if at.is_empty() {
                            key.clone()
                        } else {
                            format!("{at}/{key}")
                        };
                        (
                            key.clone(),
                            resolve_lenient(value, model, calls, &at, problems),
                        )
                    })
                    .collect(),
            )
        }
        serde_json::Value::Array(items) => Value::List(
            items
                .iter()
                .enumerate()
                .map(|(index, item)| {
                    resolve_lenient(item, model, calls, &format!("{at}/{index}"), problems)
                })
                .collect(),
        ),
        leaf => resolve(leaf, model, calls).unwrap_or_else(|_| {
            problems.push(at.to_owned());
            Value::Null
        }),
    }
}

/// The ids a component names as its children: `children` (a list of ids), then `child`.
fn child_ids(component: &Component) -> Result<Vec<ComponentId>, String> {
    let mut ids = Vec::new();
    match component.properties.get("children") {
        None => {}
        Some(serde_json::Value::Array(list)) => {
            for id in list {
                let id = id
                    .as_str()
                    .ok_or_else(|| "`children` must be a list of component ids".to_owned())?;
                ids.push(ComponentId::from(id));
            }
        }
        Some(_) => return Err("`children` must be a list of component ids".to_owned()),
    }
    match component.properties.get("child") {
        None => {}
        Some(serde_json::Value::String(id)) => ids.push(ComponentId::from(id.as_str())),
        Some(_) => return Err("`child` must be a component id".to_owned()),
    }
    Ok(ids)
}

/// The node of one component: its properties resolved and checked, or why it is not drawn.
fn node_of(
    component: &Component,
    surface: &Surface,
    edits: &BTreeMap<ComponentId, serde_json::Value>,
    catalogue: &dyn Catalogue,
) -> Node {
    let mut node = Node {
        id: component.id.clone(),
        kind: component.kind.clone(),
        status: NodeStatus::Ok,
        props: BTreeMap::new(),
        child_ids: Vec::new(),
    };
    let Some(rules) = catalogue.spec(&component.kind) else {
        node.status = NodeStatus::Unknown;
        return node;
    };

    let mut problem: Option<String> = None;
    let mut props = BTreeMap::new();
    for (key, value) in &component.properties {
        // The children are ids, and the action is the core's own: neither is a property to draw.
        if matches!(key.as_str(), "children" | "child" | "action") {
            continue;
        }
        match resolve(value, &surface.data_model, Calls::Refuse) {
            Ok(value) => {
                props.insert(key.clone(), value);
            }
            Err(why) => {
                problem.get_or_insert(format!("`{key}`: {why}"));
            }
        }
    }
    // What the person typed into an unbound component stands in for its literal value.
    if let (Some(edit), Some(property)) = (edits.get(&component.id), rules.edit()) {
        props.insert(property.to_owned(), Value::from_json(edit));
    }
    match child_ids(component) {
        Ok(ids) => node.child_ids = ids,
        Err(why) => {
            problem.get_or_insert(why);
        }
    }
    if problem.is_none() {
        problem = rules
            .required()
            .iter()
            .find(|property| !props.contains_key(property.as_str()))
            .map(|property| format!("missing property `{property}`"));
    }
    if problem.is_none()
        && let Some(check) = rules.check()
    {
        let mut checked = props.clone();
        match check(&mut checked) {
            Ok(()) => props = checked,
            Err(why) => problem = Some(why),
        }
    }
    node.props = props;
    if let Some(reason) = problem {
        node.status = NodeStatus::Invalid(reason);
        node.child_ids.clear();
    }
    node
}

/// Marks a node as part of a loop, or too deep: it draws as a notice and has no children.
fn mark_cycle(nodes: &mut BTreeMap<ComponentId, Node>, id: &ComponentId) {
    if let Some(node) = nodes.get_mut(id) {
        node.status = NodeStatus::Cycle;
        node.props.clear();
        node.child_ids.clear();
    }
}

/// Visits `id` and what it names, cutting the edge that closes a loop and every node deeper than
/// [`MAX_DEPTH`]. `path` is the ids from the root down to the parent; `done` the ids already judged.
fn visit(
    nodes: &mut BTreeMap<ComponentId, Node>,
    id: &ComponentId,
    path: &mut Vec<ComponentId>,
    done: &mut BTreeSet<ComponentId>,
) {
    if done.contains(id) || !nodes.contains_key(id) {
        return;
    }
    if path.len() >= MAX_DEPTH {
        mark_cycle(nodes, id);
        done.insert(id.clone());
        return;
    }
    path.push(id.clone());
    let children = nodes
        .get(id)
        .map(|node| node.child_ids.clone())
        .unwrap_or_default();
    for child in &children {
        if path.contains(child) {
            mark_cycle(nodes, id);
            break;
        }
        visit(nodes, child, path, done);
    }
    path.pop();
    done.insert(id.clone());
}

/// Cuts every node whose longest path from a root is deeper than [`MAX_DEPTH`].
///
/// `visit` judges each node once, so a node first reached by a short path is not looked at again
/// when another, longer path reaches it. This pass takes the depth of a node as its longest path
/// (a parent is always handled before its children, Kahn's order), so a shared node, and what hangs
/// below it, is cut when any path to it is too deep. A node nobody names counts as a root.
fn cut_too_deep(nodes: &mut BTreeMap<ComponentId, Node>) {
    let mut incoming: BTreeMap<ComponentId, usize> =
        nodes.keys().map(|id| (id.clone(), 0)).collect();
    for node in nodes.values() {
        for child in &node.child_ids {
            if let Some(count) = incoming.get_mut(child) {
                *count += 1;
            }
        }
    }
    let mut depth: BTreeMap<ComponentId, usize> = nodes.keys().map(|id| (id.clone(), 1)).collect();
    let mut ready: Vec<ComponentId> = incoming
        .iter()
        .filter(|(_, count)| **count == 0)
        .map(|(id, _)| id.clone())
        .collect();
    while let Some(id) = ready.pop() {
        let here = depth.get(&id).copied().unwrap_or(1);
        let children = nodes
            .get(&id)
            .map(|node| node.child_ids.clone())
            .unwrap_or_default();
        if here > MAX_DEPTH {
            mark_cycle(nodes, &id);
        }
        let reach = if here > MAX_DEPTH { 0 } else { here + 1 };
        for child in children {
            if reach > 0
                && let Some(deepest) = depth.get_mut(&child)
            {
                *deepest = (*deepest).max(reach);
            }
            if let Some(count) = incoming.get_mut(&child) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    ready.push(child);
                }
            }
        }
    }
}

/// The resolved view of a surface. Its revision is `0`: the core numbers the patches.
#[must_use]
pub(crate) fn build_view(
    surface: &Surface,
    edits: &BTreeMap<ComponentId, serde_json::Value>,
    catalogue: &dyn Catalogue,
    read_only: bool,
) -> View {
    let mut nodes: BTreeMap<ComponentId, Node> = surface
        .components
        .iter()
        .map(|(id, component)| (id.clone(), node_of(component, surface, edits, catalogue)))
        .collect();
    let root_id = nodes
        .contains_key(&ComponentId::new("root"))
        .then(|| ComponentId::new("root"));
    // The root is judged first, so a loop is cut at the edge that comes back to it.
    let order: Vec<ComponentId> = root_id
        .iter()
        .cloned()
        .chain(nodes.keys().cloned())
        .collect();
    let mut done = BTreeSet::new();
    for id in &order {
        visit(&mut nodes, id, &mut Vec::new(), &mut done);
    }
    cut_too_deep(&mut nodes);
    View {
        revision: 0,
        nodes,
        root_id,
        read_only,
    }
}

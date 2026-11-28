//! The resolved view: what the core tells the renderer to draw.
//!
//! These types are the protocol between the core and a renderer, not A2UI JSON. They are plain data
//! with no logic beyond folding a patch into a [`View`], and their serde shape is the contract a
//! renderer reads: camelCase fields, a [`NodeStatus`] that is a lowercase word or
//! `{"invalid": reason}`, and a [`Value`] that is plain JSON.
//!
//! The core has already bound every `@path`, checked every component and cut every loop, so the
//! renderer only maps a [`Node`] to a widget.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::protocol::{ComponentId, SurfaceId};

/// The largest whole number an `f64` holds exactly: 2^53.
const EXACT_INTEGER: f64 = 9_007_199_254_740_992.0;

/// A resolved property value: the closed set of shapes JSON has.
///
/// A number is always an `f64` (an integer is exact up to 2^53). On the wire
/// a whole number is written as an integer, so `1290` reads back as `1290`, not `1290.0`.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A string.
    String(String),
    /// A number.
    Number(f64),
    /// A boolean.
    Bool(bool),
    /// A list.
    List(Vec<Value>),
    /// A map from a name to a value.
    Map(BTreeMap<String, Value>),
    /// The absence of a value.
    Null,
}

impl Value {
    /// The value of a JSON document. A number that `f64` cannot hold becomes `Null` (it was NaN).
    #[must_use]
    pub fn from_json(json: &serde_json::Value) -> Self {
        match json {
            serde_json::Value::Null => Self::Null,
            serde_json::Value::Bool(flag) => Self::Bool(*flag),
            // A number f64 cannot hold is `null`, never NaN: NaN is not a JSON value and would
            // not equal itself, so the same document would diff against itself forever.
            serde_json::Value::Number(number) => number.as_f64().map_or(Self::Null, Self::Number),
            serde_json::Value::String(text) => Self::String(text.clone()),
            serde_json::Value::Array(items) => {
                Self::List(items.iter().map(Self::from_json).collect())
            }
            serde_json::Value::Object(entries) => Self::Map(
                entries
                    .iter()
                    .map(|(key, value)| (key.clone(), Self::from_json(value)))
                    .collect(),
            ),
        }
    }

    /// The value as a JSON document. A whole number up to 2^53 becomes an integer; a number that
    /// JSON cannot hold (NaN, infinity) becomes `null`.
    #[must_use]
    pub fn to_json(&self) -> serde_json::Value {
        match self {
            Self::Null => serde_json::Value::Null,
            Self::Bool(flag) => serde_json::Value::Bool(*flag),
            Self::String(text) => serde_json::Value::String(text.clone()),
            Self::Number(number) => number_to_json(*number),
            Self::List(items) => {
                serde_json::Value::Array(items.iter().map(Self::to_json).collect())
            }
            Self::Map(entries) => serde_json::Value::Object(
                entries
                    .iter()
                    .map(|(key, value)| (key.clone(), value.to_json()))
                    .collect(),
            ),
        }
    }

    /// The text, if this is a string.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "the value is a whole number inside the exact range, checked just above"
)]
fn number_to_json(number: f64) -> serde_json::Value {
    if number.fract() == 0.0 && number.abs() <= EXACT_INTEGER {
        serde_json::Value::from(number as i64)
    } else {
        serde_json::Number::from_f64(number)
            .map_or(serde_json::Value::Null, serde_json::Value::Number)
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_json().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        serde_json::Value::deserialize(deserializer).map(|json| Self::from_json(&json))
    }
}

/// Why a node is not drawn as its catalogue widget, or that it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeStatus {
    /// The component is valid and its catalogue widget is drawn.
    Ok,
    /// The catalogue does not name the component's kind.
    Unknown,
    /// The component's properties do not fit its kind; the reason is one sentence a person can read.
    Invalid(String),
    /// The component closes a loop, or nests too deep.
    Cycle,
}

/// One resolved component.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    /// The component's id, unique within its surface.
    pub id: ComponentId,
    /// The component kind, as the catalogue names it.
    pub kind: String,
    /// Whether the node is drawn as its widget, and if not, why.
    pub status: NodeStatus,
    /// The properties with every binding resolved; a table cell is already a string.
    pub props: BTreeMap<String, Value>,
    /// The ids of the children the core found, in order.
    pub child_ids: Vec<ComponentId>,
}

/// What changed in one surface since the last patch; the first patch holds the whole surface.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewPatch {
    /// The surface this patch is about.
    pub surface_id: SurfaceId,
    /// Grows with every patch of the surface, from 1; a host ignores one it has already seen.
    pub revision: u64,
    /// The nodes that are new or changed, in id order.
    pub upserted: Vec<Node>,
    /// The ids of the nodes that are gone, in id order.
    pub removed: Vec<ComponentId>,
    /// The node that mounts the surface, if the agent has sent one.
    pub root_id: Option<ComponentId>,
    /// Whether the host forbids the person to act on the surface.
    pub read_only: bool,
    /// Whether the surface is gone.
    pub deleted: bool,
}

/// One surface's view, as a renderer holds it: the nodes by id, folded from the patches.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct View {
    /// The revision of the last patch applied; `0` before the first.
    pub revision: u64,
    /// The nodes, by id.
    pub nodes: BTreeMap<ComponentId, Node>,
    /// The node that mounts the surface.
    pub root_id: Option<ComponentId>,
    /// Whether the host forbids the person to act on the surface.
    pub read_only: bool,
}

impl View {
    /// Folds `patch` into the view. A patch whose revision is not newer than the view's is
    /// ignored, as a renderer's host does; the return value says whether it was applied.
    pub fn apply(&mut self, patch: &ViewPatch) -> bool {
        if patch.revision <= self.revision {
            return false;
        }
        self.revision = patch.revision;
        for id in &patch.removed {
            self.nodes.remove(id);
        }
        for node in &patch.upserted {
            self.nodes.insert(node.id.clone(), node.clone());
        }
        self.root_id.clone_from(&patch.root_id);
        self.read_only = patch.read_only;
        true
    }

    /// The whole view as one patch of `surface_id`: what a renderer that has seen nothing needs.
    #[must_use]
    pub fn to_patch(&self, surface_id: &SurfaceId) -> ViewPatch {
        ViewPatch {
            surface_id: surface_id.clone(),
            revision: self.revision,
            upserted: self.nodes.values().cloned().collect(),
            removed: Vec::new(),
            root_id: self.root_id.clone(),
            read_only: self.read_only,
            deleted: false,
        }
    }

    /// The patch that turns `self` into `next`: the nodes that are new or changed and the ids that
    /// are gone, with the root and the read-only flag of `next`. `None` when nothing differs.
    /// The patch carries `self.revision + 1`.
    #[must_use]
    pub fn diff(&self, next: &Self, surface_id: &SurfaceId) -> Option<ViewPatch> {
        let upserted: Vec<Node> = next
            .nodes
            .iter()
            .filter(|(id, node)| self.nodes.get(*id) != Some(node))
            .map(|(_, node)| node.clone())
            .collect();
        let removed: Vec<ComponentId> = self
            .nodes
            .keys()
            .filter(|id| !next.nodes.contains_key(*id))
            .cloned()
            .collect();
        if upserted.is_empty()
            && removed.is_empty()
            && self.root_id == next.root_id
            && self.read_only == next.read_only
        {
            return None;
        }
        Some(ViewPatch {
            surface_id: surface_id.clone(),
            revision: self.revision + 1,
            upserted,
            removed,
            root_id: next.root_id.clone(),
            read_only: next.read_only,
            deleted: false,
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, reason = "a test that cannot set up should panic")]

    use super::*;

    fn node(id: &str, text: &str) -> Node {
        Node {
            id: ComponentId::new(id),
            kind: "text".to_owned(),
            status: NodeStatus::Ok,
            props: BTreeMap::from([("text".to_owned(), Value::String(text.to_owned()))]),
            child_ids: Vec::new(),
        }
    }

    #[test]
    fn a_number_is_never_nan() {
        let value = Value::from_json(&serde_json::json!(u64::MAX));
        assert!(matches!(value, Value::Number(number) if !number.is_nan()));
        assert_eq!(
            Value::from_json(&serde_json::json!(1.5)),
            Value::Number(1.5)
        );
    }

    #[test]
    fn a_whole_number_is_written_as_an_integer_and_reads_back() {
        let json = r#"{"a":1290,"b":0.5,"c":[true,null,"x"]}"#;
        let value: Value = serde_json::from_str(json).expect("a value");
        assert_eq!(
            value,
            Value::Map(BTreeMap::from([
                ("a".to_owned(), Value::Number(1290.0)),
                ("b".to_owned(), Value::Number(0.5)),
                (
                    "c".to_owned(),
                    Value::List(vec![
                        Value::Bool(true),
                        Value::Null,
                        Value::String("x".to_owned())
                    ])
                ),
            ]))
        );
        assert_eq!(serde_json::to_string(&value).expect("back"), json);
    }

    #[test]
    fn a_status_is_a_word_or_an_invalid_reason() {
        assert_eq!(
            serde_json::to_string(&NodeStatus::Cycle).expect("json"),
            r#""cycle""#
        );
        assert_eq!(
            serde_json::to_string(&NodeStatus::Invalid("why".to_owned())).expect("json"),
            r#"{"invalid":"why"}"#
        );
    }

    #[test]
    fn a_diff_holds_only_what_changed_and_folds_back() {
        let id = SurfaceId::new("s");
        let mut before = View::default();
        let first = View {
            nodes: BTreeMap::from([
                (ComponentId::new("a"), node("a", "one")),
                (ComponentId::new("b"), node("b", "two")),
            ]),
            root_id: Some(ComponentId::new("a")),
            ..View::default()
        };
        let patch = before.diff(&first, &id).expect("everything is new");
        assert_eq!(patch.revision, 1);
        assert_eq!(patch.upserted.len(), 2);
        assert!(before.apply(&patch));

        let mut second = before.clone();
        second
            .nodes
            .insert(ComponentId::new("a"), node("a", "changed"));
        second.nodes.remove(&ComponentId::new("b"));
        let patch = before.diff(&second, &id).expect("one changed, one gone");
        assert_eq!(patch.revision, 2);
        assert_eq!(patch.upserted, vec![node("a", "changed")]);
        assert_eq!(patch.removed, vec![ComponentId::new("b")]);
        assert!(before.apply(&patch));
        assert_eq!(before.nodes, second.nodes);

        assert!(before.diff(&second, &id).is_none(), "nothing differs");
        assert!(!before.apply(&patch), "a patch seen twice is ignored");
    }
}

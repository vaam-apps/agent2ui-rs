//! The default adapter of the catalogue port: the component kinds a renderer draws, and their rules.
//!
//! The protocol is catalogue-agnostic, and so is the domain: a component's properties are an open
//! map. The resolved view is not. Its statuses say that a kind is `unknown` to the catalogue and
//! that a component's properties do not fit its kind (`invalid`), so the engine needs to know which
//! kinds the renderer draws, what each requires, which property the person edits, and any check on
//! the shape of its data. That is all a [`StaticCatalogue`] holds. The widgets are the renderer's.
//!
//! [`StaticCatalogue::standard`] is the catalogue the golden fixtures of `agent2ui-testkit` use;
//! [`StaticCatalogue::new`] and [`StaticCatalogue::with`] build any other.

use std::collections::BTreeMap;

use agent2ui_domain::ComponentSpec;
use agent2ui_domain::view::Value;
use agent2ui_ports::Catalogue;

/// A catalogue of exactly the kinds it was built with.
#[derive(Debug, Clone, Default)]
pub struct StaticCatalogue {
    kinds: BTreeMap<String, ComponentSpec>,
}

impl StaticCatalogue {
    /// A catalogue of these kinds, each with its rules.
    pub fn new<I, S>(kinds: I) -> Self
    where
        I: IntoIterator<Item = (S, ComponentSpec)>,
        S: Into<String>,
    {
        Self {
            kinds: kinds
                .into_iter()
                .map(|(kind, spec)| (kind.into(), spec))
                .collect(),
        }
    }

    /// Adds a kind, or replaces its rules.
    #[must_use]
    pub fn with(mut self, kind: impl Into<String>, spec: ComponentSpec) -> Self {
        self.kinds.insert(kind.into(), spec);
        self
    }

    /// The standard catalogue:
    ///
    /// | Kind | Requires | The person edits |
    /// |---|---|---|
    /// | `text` | `text` | |
    /// | `card` | `title` | |
    /// | `stat` | `label`, `value` | |
    /// | `table` | `columns`, `rows` (checked: one text cell per column) | |
    /// | `barChart` | `items` | |
    /// | `choices` | `label`, `options`, `selectedId` | `selectedId` |
    /// | `input` | `label` | `value` |
    /// | `button` | `label` | |
    /// | `sources` | `items` | |
    /// | `earlierVersion` | `version`, `summary` | |
    #[must_use]
    pub fn standard() -> Self {
        Self::default()
            .with("text", ComponentSpec::new().requires(["text"]))
            .with("card", ComponentSpec::new().requires(["title"]))
            .with("stat", ComponentSpec::new().requires(["label", "value"]))
            .with(
                "table",
                ComponentSpec::new()
                    .requires(["columns", "rows"])
                    .checked(check_table),
            )
            .with("barChart", ComponentSpec::new().requires(["items"]))
            .with(
                "choices",
                ComponentSpec::new()
                    .requires(["label", "options", "selectedId"])
                    .edits("selectedId"),
            )
            .with(
                "input",
                ComponentSpec::new().requires(["label"]).edits("value"),
            )
            .with("button", ComponentSpec::new().requires(["label"]))
            .with("sources", ComponentSpec::new().requires(["items"]))
            .with(
                "earlierVersion",
                ComponentSpec::new().requires(["version", "summary"]),
            )
    }
}

impl Catalogue for StaticCatalogue {
    fn spec(&self, kind: &str) -> Option<&ComponentSpec> {
        self.kinds.get(kind)
    }
}

/// A table's columns are names, and each row has one cell per column; a cell that is a number or a
/// flag becomes text, so the renderer draws strings only.
fn check_table(props: &mut BTreeMap<String, Value>) -> Result<(), String> {
    let Some(Value::List(columns)) = props.get("columns") else {
        return Err("`columns` must be a list of names".to_owned());
    };
    if !columns
        .iter()
        .all(|column| matches!(column, Value::String(_)))
    {
        return Err("every column must be a name".to_owned());
    }
    let width = columns.len();
    let Some(Value::List(rows)) = props.get_mut("rows") else {
        return Err("`rows` must be a list of rows".to_owned());
    };
    for row in rows {
        let Value::List(cells) = row else {
            return Err("every row must be a list of cells".to_owned());
        };
        if cells.len() != width {
            return Err("every row must have one text cell per column".to_owned());
        }
        for cell in cells {
            let text = match cell {
                Value::String(text) => text.clone(),
                Value::Number(number) => number_text(*number),
                Value::Bool(flag) => flag.to_string(),
                _ => return Err("a table cell must be text, a number or a flag".to_owned()),
            };
            *cell = Value::String(text);
        }
    }
    Ok(())
}

/// A number as a person reads it: `14`, not `14.0`.
fn number_text(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 1e15 {
        format!("{number:.0}")
    } else {
        number.to_string()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, reason = "a test that cannot set up should panic")]

    use agent2ui_testkit::catalogue_conformance;

    use super::*;

    fn props(rows: Value) -> BTreeMap<String, Value> {
        BTreeMap::from([
            (
                "columns".to_owned(),
                Value::List(vec![Value::String("a".into()), Value::String("b".into())]),
            ),
            ("rows".to_owned(), rows),
        ])
    }

    #[test]
    fn it_returns_the_rules_of_its_kinds_only() {
        let catalogue = StaticCatalogue::new([
            ("Text", ComponentSpec::default()),
            (
                "TextField",
                ComponentSpec::new().requires(["label"]).edits("value"),
            ),
        ]);
        let field = catalogue.spec("TextField");
        assert_eq!(field.and_then(ComponentSpec::edit), Some("value"));
        assert!(catalogue.spec("Chart").is_none());
        assert!(catalogue.spec("text").is_none(), "kinds are case sensitive");
    }

    #[test]
    fn the_empty_catalogue_names_no_kind() {
        assert!(StaticCatalogue::default().spec("text").is_none());
    }

    #[test]
    fn the_standard_catalogue_conforms_and_names_its_edit_properties() {
        let catalogue = StaticCatalogue::standard();
        catalogue_conformance(&catalogue, "table", "Table");
        let edits = |kind: &str| catalogue.spec(kind).and_then(ComponentSpec::edit);
        assert_eq!(edits("input"), Some("value"));
        assert_eq!(edits("choices"), Some("selectedId"));
        assert_eq!(edits("text"), None);
        assert!(catalogue.spec("table").is_some_and(|s| s.check().is_some()));
    }

    #[test]
    fn a_numeric_or_flag_cell_becomes_text() {
        let mut table = props(Value::List(vec![Value::List(vec![
            Value::Number(14.0),
            Value::Bool(true),
        ])]));
        check_table(&mut table).expect("cells that are scalars");
        assert_eq!(
            table["rows"],
            Value::List(vec![Value::List(vec![
                Value::String("14".into()),
                Value::String("true".into())
            ])])
        );
        assert_eq!(number_text(0.5), "0.5");
        assert_eq!(number_text(-3.0), "-3");
    }

    #[test]
    fn a_ragged_row_or_a_structured_cell_does_not_fit() {
        let ragged = Value::List(vec![Value::List(vec![Value::String("x".into())])]);
        assert_eq!(
            check_table(&mut props(ragged)),
            Err("every row must have one text cell per column".to_owned())
        );
        let structured = Value::List(vec![Value::List(vec![Value::Null, Value::Null])]);
        assert!(check_table(&mut props(structured)).is_err());
    }
}

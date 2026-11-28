//! The default adapter of the catalogue port: a fixed list of component kinds and their rules.
//!
//! **Skeleton.** The real catalogue (its components and their properties) lands in the next change.

use agent2ui_domain::ComponentSpec;
use agent2ui_ports::Catalogue;

/// A catalogue of exactly the kinds it was built with.
#[derive(Debug, Clone, Default)]
pub struct StaticCatalogue {
    kinds: Vec<(String, ComponentSpec)>,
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
}

impl Catalogue for StaticCatalogue {
    fn spec(&self, kind: &str) -> Option<&ComponentSpec> {
        self.kinds
            .iter()
            .find(|(name, _)| name == kind)
            .map(|(_, spec)| spec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent2ui_testkit::catalogue_conformance;

    fn catalogue() -> StaticCatalogue {
        StaticCatalogue::new([
            ("Text", ComponentSpec::default()),
            (
                "TextField",
                ComponentSpec {
                    required_props: vec!["label".into()],
                    editable_prop: Some("value".into()),
                },
            ),
        ])
    }

    #[test]
    fn it_returns_the_rules_of_its_kinds_only() {
        let catalogue = catalogue();
        let field = catalogue.spec("TextField");
        assert_eq!(
            field.map(|s| s.editable_prop.as_deref()),
            Some(Some("value"))
        );
        assert!(catalogue.spec("Chart").is_none());
    }

    #[test]
    fn it_conforms() {
        catalogue_conformance(&catalogue(), "Text", "Chart");
    }
}

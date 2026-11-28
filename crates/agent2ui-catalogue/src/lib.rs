//! The default adapter of the catalogue port: a fixed list of component names.
//!
//! **Skeleton.** The real catalogue (its components and their properties) lands in the next change.

use agent2ui_ports::Catalogue;

/// A catalogue that supports exactly the names it was built with.
#[derive(Debug, Clone, Default)]
pub struct StaticCatalogue {
    names: Vec<String>,
}

impl StaticCatalogue {
    /// A catalogue of these component names.
    pub fn new<I, S>(names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            names: names.into_iter().map(Into::into).collect(),
        }
    }
}

impl Catalogue for StaticCatalogue {
    fn supports(&self, component: &str) -> bool {
        self.names.iter().any(|name| name == component)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent2ui_testkit::catalogue_conformance;

    #[test]
    fn it_supports_only_its_names() {
        let catalogue = StaticCatalogue::new(["Text", "Button"]);
        assert!(catalogue.supports("Text"));
        assert!(!catalogue.supports("Chart"));
    }

    #[test]
    fn it_conforms() {
        catalogue_conformance(&StaticCatalogue::new(["Text"]), "Text");
    }
}

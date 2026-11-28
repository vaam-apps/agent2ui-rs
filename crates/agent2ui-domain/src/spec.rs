//! What the core knows about one component kind.

use std::collections::BTreeMap;

use crate::view::Value;

/// A check on a kind's resolved properties. It may rewrite them (a table cell becomes text) and
/// returns the reason in one sentence when they do not fit.
pub type Check = fn(&mut BTreeMap<String, Value>) -> Result<(), String>;

/// The rules of one component kind: what it requires, which property a person edits, and any
/// check on the shape of its data. The widgets are the renderer's.
#[derive(Debug, Clone, Default)]
pub struct ComponentSpec {
    required: Vec<String>,
    edit: Option<String>,
    check: Option<Check>,
}

impl ComponentSpec {
    /// A kind with no requirement.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The properties the kind cannot be drawn without.
    #[must_use]
    pub fn requires<I, S>(mut self, required: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.required = required.into_iter().map(Into::into).collect();
        self
    }

    /// The property the person edits (`value` of an input, `selectedId` of a choice).
    #[must_use]
    pub fn edits(mut self, property: impl Into<String>) -> Self {
        self.edit = Some(property.into());
        self
    }

    /// A check on the resolved properties.
    #[must_use]
    pub fn checked(mut self, check: Check) -> Self {
        self.check = Some(check);
        self
    }

    /// The properties the kind cannot be drawn without.
    #[must_use]
    pub fn required(&self) -> &[String] {
        &self.required
    }

    /// The property the person edits, if the kind has one.
    #[must_use]
    pub fn edit(&self) -> Option<&str> {
        self.edit.as_deref()
    }

    /// The check on the resolved properties, if the kind has one.
    #[must_use]
    pub fn check(&self) -> Option<Check> {
        self.check
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spec_says_what_it_was_built_with() {
        let spec = ComponentSpec::new()
            .requires(["label"])
            .edits("value")
            .checked(|_| Ok(()));
        assert_eq!(spec.required(), ["label".to_owned()]);
        assert_eq!(spec.edit(), Some("value"));
        assert!(spec.check().is_some());
        let bare = ComponentSpec::default();
        assert!(bare.required().is_empty() && bare.edit().is_none() && bare.check().is_none());
    }
}

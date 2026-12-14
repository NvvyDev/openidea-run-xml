use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Configuration {
    pub name: String,
    pub kind: Kind,
    pub options: BTreeMap<String, String>,
    pub lists: BTreeMap<String, Vec<String>>,
    pub env: Vec<(String, String)>,
}

impl Configuration {
    pub fn option(&self, name: &str) -> Option<&str> {
        self.options.get(name).map(|value| value.trim()).filter(|value| !value.is_empty())
    }

    pub fn list(&self, name: &str) -> &[String] {
        self.lists.get(name).map_or(&[], Vec::as_slice)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Gradle,
    Shell,
    Docker(Option<String>),
    Other(String),
}

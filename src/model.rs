use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Configuration {
    pub name: String,
    pub kind: Kind,
    pub options: BTreeMap<String, String>,
    pub tasks: Vec<String>,
    pub env: Vec<(String, String)>,
}

impl Configuration {
    pub fn option(&self, name: &str) -> Option<&str> {
        self.options.get(name).map(|value| value.trim()).filter(|value| !value.is_empty())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Gradle,
    Shell,
    Other(String),
}

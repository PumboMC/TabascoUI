//! A candidate: the texts of every config file. It is applied whole or not at
//! all.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Candidate {
    files: BTreeMap<String, String>,
}

impl Candidate {
    /// File names (`config.toml`, `tablist.toml`, …) with their texts.
    pub fn from_texts(texts: impl IntoIterator<Item = (String, String)>) -> Candidate {
        Candidate { files: texts.into_iter().collect() }
    }

    pub fn text(&self, file: &str) -> Option<&str> {
        self.files.get(file).map(String::as_str)
    }
}

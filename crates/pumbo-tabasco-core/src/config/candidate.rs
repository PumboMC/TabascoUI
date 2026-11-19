//! A candidate: the texts of every config file. It is applied whole or not at
//! all.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Candidate {
    files: BTreeMap<String, String>,
    /// Files whose feature stays off; `config.toml` among them means defaults.
    off: BTreeSet<String>,
}

impl Candidate {
    /// File names (`config.toml`, `tablist.toml`, …) with their texts.
    pub fn from_texts(texts: impl IntoIterator<Item = (String, String)>) -> Candidate {
        Candidate { files: texts.into_iter().collect(), off: BTreeSet::new() }
    }

    /// The same without `file`: the feature of that file is off.
    pub fn off(mut self, file: &str) -> Candidate {
        self.files.remove(file);
        self.off.insert(file.into());
        self
    }

    pub fn is_off(&self, file: &str) -> bool {
        self.off.contains(file)
    }

    pub fn text(&self, file: &str) -> Option<&str> {
        self.files.get(file).map(String::as_str)
    }
}

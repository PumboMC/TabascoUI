//! A candidate: the texts of every config file. It is applied whole or not at
//! all.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Candidate {
    files: BTreeMap<String, String>,
    /// Files whose feature stays off; `config.toml` among them means defaults.
    off: BTreeSet<String>,
    /// The names of the images in `images/` (`coin` for `coin.png`).
    images: BTreeSet<String>,
    /// The character of each image as the data folder keeps them; an image
    /// without one gets the first free one at the commit.
    glyphs: BTreeMap<String, char>,
}

impl Candidate {
    /// File names (`config.toml`, `tablist.toml`, …) with their texts.
    pub fn from_texts(texts: impl IntoIterator<Item = (String, String)>) -> Candidate {
        Candidate { files: texts.into_iter().collect(), ..Candidate::default() }
    }

    /// The same with the images `names` in place of the ones before.
    pub fn with_images(mut self, names: impl IntoIterator<Item = String>) -> Candidate {
        self.images = names.into_iter().collect();
        self
    }

    /// The same with the characters `glyphs` of the images, in place of the ones before.
    pub fn with_glyphs(mut self, glyphs: BTreeMap<String, char>) -> Candidate {
        self.glyphs = glyphs;
        self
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

    /// The names of the files with a text.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    pub fn images(&self) -> &BTreeSet<String> {
        &self.images
    }

    pub fn glyphs(&self) -> &BTreeMap<String, char> {
        &self.glyphs
    }
}

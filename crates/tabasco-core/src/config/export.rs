//! The whole configuration as one document: the tree of
//! every file and its schema, for an editor and for moving a configuration to
//! another server. The document names the images with their SHA-1 and their
//! characters in the pack, so another server keeps them; it does not carry
//! the images.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};
use sha1::{Digest, Sha1};

use super::candidate::Candidate;
use super::format::{self, FormatError};
use super::read::Problem;
use crate::pack;

/// The format of the document this version writes and reads.
pub const FORMAT: u64 = 1;
const PLUGIN: &str = "TabascoUI";

fn problem(file: &str, key: impl Into<String>, message: impl Into<String>) -> Problem {
    Problem { file: file.into(), key: key.into(), message: message.into(), line: None, warning: false }
}

fn mistake(file: &str, e: FormatError) -> Problem {
    Problem { line: e.line, ..problem(file, e.key, e.message) }
}

/// The document of the files of `candidate` that have a schema in `schemas`,
/// written by `version`. `images` are the files of `images/` by name; the
/// document names each with its SHA-1.
pub fn document(
    candidate: &Candidate,
    schemas: &BTreeMap<String, Value>,
    version: &str,
    images: &BTreeMap<String, Vec<u8>>,
) -> Result<Value, Vec<Problem>> {
    let (mut files, mut problems) = (Map::new(), Vec::new());
    for file in schemas.keys() {
        match candidate.text(file).map(format::parse) {
            Some(Ok(tree)) => {
                files.insert(file.clone(), tree);
            }
            Some(Err(e)) => problems.push(mistake(file, e)),
            None => {}
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let images: Vec<Value> =
        images.iter().map(|(name, png)| json!({ "name": name, "sha1": format!("{:x}", Sha1::digest(png)) })).collect();
    let mut document = json!({ "format": FORMAT, "plugin": PLUGIN, "version": version, "files": files, "schema": schemas, "images": images });
    if !candidate.glyphs().is_empty()
        && let Some(document) = document.as_object_mut()
    {
        let glyphs = candidate.glyphs().iter().map(|(name, glyph)| (name.clone(), json!(pack::code(*glyph))));
        document.insert("glyphs".into(), Value::Object(glyphs.collect()));
    }
    Ok(document)
}

/// The character of every image a document names, when it names them; a
/// code that is no character of the pack is left out.
pub fn glyphs(text: &str) -> Option<BTreeMap<String, char>> {
    let document: Value = serde_json::from_str(text).ok()?;
    let glyphs = document.get("glyphs")?.as_object()?;
    Some(glyphs.iter().filter_map(|(name, code)| Some((name.clone(), pack::from_code(code.as_str()?)?))).collect())
}

/// The texts of the files of a document. Each file of `files` (its name and
/// template) that the document holds is written from its tree, with the
/// descriptions of its schema in `schemas` under the comments at the top of
/// the template; a file the document lacks is its template. `name` names the
/// document in problems.
pub fn read(
    name: &str,
    text: &str,
    files: &[(&str, &str)],
    schemas: &BTreeMap<String, Value>,
) -> Result<Vec<(String, String)>, Vec<Problem>> {
    let document: Value =
        serde_json::from_str(text).map_err(|e| vec![problem(name, "", format!("is no JSON: {e}"))])?;
    let shown = |key: &str| match document.get(key) {
        None => "missing".to_string(),
        Some(Value::String(text)) => text.clone(),
        Some(value) => value.to_string(),
    };
    if document.get("plugin") != Some(&json!(PLUGIN)) {
        return Err(vec![problem(name, "plugin", format!("is {}; this is no document of {PLUGIN}", shown("plugin")))]);
    }
    if document.get("format").and_then(Value::as_u64) != Some(FORMAT) {
        let message = format!("is {}; this version of {PLUGIN} reads format {FORMAT}", shown("format"));
        return Err(vec![problem(name, "format", message)]);
    }
    let Some(trees) = document.get("files").and_then(Value::as_object) else {
        return Err(vec![problem(name, "files", "has to be a table of the files")]);
    };
    let known: Vec<&str> = files.iter().map(|(file, _)| *file).collect();
    let mut problems: Vec<Problem> = trees
        .keys()
        .filter(|file| !known.contains(&file.as_str()))
        .map(|file| {
            problem(name, format!("files.{file}"), format!("no file of {PLUGIN}; its files are {}", known.join(", ")))
        })
        .collect();
    let mut out = Vec::new();
    for (file, template) in files {
        let Some(tree) = trees.get(*file) else {
            out.push((file.to_string(), template.to_string()));
            continue;
        };
        match format::write(tree, schemas.get(*file).unwrap_or(&Value::Null), template) {
            Ok(text) => out.push((file.to_string(), text)),
            Err(e) => problems.push(mistake(file, e)),
        }
    }
    if problems.is_empty() { Ok(out) } else { Err(problems) }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::{Value, json};
    use sha1::{Digest, Sha1};

    use super::*;
    use crate::api::Caps;
    use crate::api::config::Candidate;
    use crate::config::{format, schema};
    use crate::engine::Core;

    /// Something in every file: a key with a colon, a text with a backslash
    /// and quotes, a design, two boards, two formats, one of them in parts, an
    /// animation and two conditions, one of them with cases.
    const FILES: &[(&str, &str)] = &[
        (
            "config.toml",
            "language = \"pl\"\n\n[features]\nchat = true\n\n[placeholders.refresh]\n\"pumboperms_meta:rank\" = 5000\n",
        ),
        (
            "tablist.toml",
            "header = ['&6\\<b> \"x\"', \"%animation:wave%\"]\nfooter = []\n\n[[designs]]\nwhen = \"slow\"\nheader = [\"&cslow\"]\n",
        ),
        ("nametags.toml", "prefix = \"&7[{prefix}] \"\ncolor = \"gold\"\n"),
        (
            "scoreboard.toml",
            "[[boards]]\nwhen = \"slow\"\ntitle = \"A\"\nlines = [\"a\", \"\"]\n\n[[boards]]\ntitle = \"B\"\nlines = [\"%condition:slow%\"]\n",
        ),
        (
            "chat.toml",
            "[mentions]\nhighlight = \"\"\n\n[[formats]]\nformat = \"{name}: {message}\"\n\n[[formats]]\nwhen = \"slow\"\n\
             parts = [{ text = \"{name}\", hover = [\"a\", \"b\"], copy = \"{name}\" }, { text = \": {message}\" }]\n",
        ),
        ("animations.toml", "[wave]\ninterval-ms = 200\nframes = [\"a\", \"b\"]\n"),
        (
            "conditions.toml",
            "[slow]\nconditions = [\"%tabasco_ping% >= 150\"]\ntrue = \"&cslow\"\nfalse = \"&afast\"\n\n\
             [ping]\ncases = [{ if = \"%tabasco_ping% < 80\", show = \"&a\" }, { if = [\"%tabasco_ping% < 200\"], show = \"&e\" }]\nelse = \"&c\"\n",
        ),
    ];

    fn texts() -> Vec<(String, String)> {
        FILES.iter().map(|(file, text)| (file.to_string(), text.to_string())).collect()
    }

    /// The templates of the files: a line of comment each.
    fn templates() -> Vec<(&'static str, &'static str)> {
        FILES.iter().map(|(file, _)| (*file, "# the template\n")).collect()
    }

    fn exported(images: &BTreeMap<String, Vec<u8>>) -> Value {
        let schemas = schema::files(&crate::modules::all());
        document(&Candidate::from_texts(texts()), &schemas, "1.2.3", images).expect("a document")
    }

    fn import(document: &Value) -> Result<Vec<(String, String)>, Vec<crate::api::config::Problem>> {
        read("import/x.json", &document.to_string(), &templates(), &schema::files(&crate::modules::all()))
    }

    #[test]
    fn export_then_import_gives_the_same_config() {
        let back = import(&exported(&BTreeMap::new())).expect("read back");
        assert_eq!(
            back.iter().map(|(file, _)| file.as_str()).collect::<Vec<_>>(),
            FILES.iter().map(|(f, _)| *f).collect::<Vec<_>>()
        );
        for ((file, text), (_, wanted)) in back.iter().zip(FILES) {
            assert_eq!(format::parse(text), format::parse(wanted), "{file}:\n{text}");
        }
        // The core runs the same configuration from both.
        let (mut one, mut two) =
            (Core::new(Caps::pumpkin(), crate::modules::all()), Core::new(Caps::pumpkin(), crate::modules::all()));
        let summary = one.commit(Candidate::from_texts(texts())).expect("the files");
        assert_eq!(two.commit(Candidate::from_texts(back)).expect("the files read back"), summary);
        assert_eq!(one.settings(), two.settings());
        for file in ["tablist.toml", "nametags.toml", "scoreboard.toml", "chat.toml"] {
            assert_eq!(one.section(file), two.section(file), "{file}");
        }
    }

    #[test]
    fn document_carries_the_schema() {
        let schemas = schema::files(&crate::modules::all());
        assert_eq!(
            schemas.keys().map(String::as_str).collect::<Vec<_>>(),
            [
                "actionbar.toml",
                "animations.toml",
                "chat.toml",
                "conditions.toml",
                "config.toml",
                "nametags.toml",
                "scoreboard.toml",
                "tablist.toml"
            ]
        );
        let png = b"\x89PNG and the rest".to_vec();
        let document = exported(&BTreeMap::from([("coin".to_string(), png.clone())]));
        assert_eq!(
            (&document["format"], &document["plugin"], &document["version"]),
            (&json!(1), &json!("TabascoUI"), &json!("1.2.3"))
        );
        assert_eq!(document["schema"]["config.toml"], schema::settings());
        assert_eq!(
            document["schema"]["tablist.toml"]["properties"]["header"]["description"],
            json!("Lines above the player list, one text per line.")
        );
        assert_eq!(document["schema"], json!(schemas));
        assert_eq!(document["files"]["config.toml"]["placeholders"]["refresh"]["pumboperms_meta:rank"], json!(5000));
        assert_eq!(document["images"], json!([{ "name": "coin", "sha1": format!("{:x}", Sha1::digest(&png)) }]));
    }

    #[test]
    fn document_carries_the_characters_of_the_images() {
        let schemas = schema::files(&crate::modules::all());
        let glyphs: BTreeMap<String, char> =
            [("coin".to_string(), '\u{E001}'), ("logo".to_string(), '\u{E000}')].into();
        let candidate = Candidate::from_texts(texts()).with_glyphs(glyphs.clone());
        let document = document(&candidate, &schemas, "1.2.3", &BTreeMap::new()).expect("a document");
        assert_eq!(document["glyphs"], json!({ "coin": "E001", "logo": "E000" }));
        assert_eq!(super::glyphs(&document.to_string()), Some(glyphs));
        // Without characters the document has none, and the format stays the same.
        let plain = exported(&BTreeMap::new());
        assert_eq!((plain.get("glyphs"), &plain["format"]), (None, &json!(1)));
        assert_eq!(super::glyphs(&plain.to_string()), None);
        assert!(import(&document).is_ok());
    }

    #[test]
    fn document_of_another_format_is_refused() {
        let document = exported(&BTreeMap::new());
        let refused = |document: &Value| match import(document) {
            Ok(texts) => panic!("read: {texts:?}"),
            Err(problems) => problems.iter().map(ToString::to_string).collect::<Vec<_>>(),
        };
        let mut other = document.clone();
        other["format"] = json!(2);
        assert_eq!(refused(&other), ["import/x.json: format: is 2; this version of TabascoUI reads format 1"]);
        let mut other = document.clone();
        other["plugin"] = json!("PumboPerms");
        assert_eq!(refused(&other), ["import/x.json: plugin: is PumboPerms; this is no document of TabascoUI"]);
        let mut other = document.clone();
        other["files"]["sidebar.toml"] = json!({});
        let problems = refused(&other);
        assert!(problems[0].starts_with("import/x.json: files.sidebar.toml: no file of TabascoUI"), "{problems:?}");
        let mut other = document.clone();
        other["files"]["tablist.toml"]["header"][1] = Value::Null;
        assert_eq!(refused(&other), ["tablist.toml: header: null is no value a file can hold"]);
        assert_eq!(refused(&json!("a text")), ["import/x.json: plugin: is missing; this is no document of TabascoUI"]);
        let schemas = schema::files(&crate::modules::all());
        let problems = read("import/x.json", "{ \"format\": 1,", &templates(), &schemas).expect_err("no JSON");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].to_string().starts_with("import/x.json: is no JSON: "), "{problems:?}");
        assert!(import(&document).is_ok());
    }
}

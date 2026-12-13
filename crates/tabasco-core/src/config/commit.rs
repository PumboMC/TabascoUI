//! The check a candidate passes before it replaces the running configuration:
//! `config.toml` read strictly, every template of every module compiled with
//! what it refers to, and the check of every module. Nothing here changes
//! anything.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use super::candidate::Candidate;
use super::format;
use super::meaning::{self, Names};
use super::read::{Problem, read};
use super::types::Settings;
use crate::api::Module;
use crate::derived::{self, Derived, animation, condition};
use crate::pack;
use crate::template::Template;

pub const CONFIG: &str = "config.toml";
/// The folder of the message files of the platform (`lang/en.toml`): plain
/// TOML the platform reads itself, checked here only for its syntax.
pub const MESSAGES: &str = "lang/";

/// A candidate that passed every check.
#[derive(Debug)]
pub struct Checked {
    pub settings: Settings,
    /// The section of each module, in the order of the modules; `null` for a
    /// module that is off.
    pub sections: Vec<Value>,
    /// Every template, compiled, by its text.
    pub templates: BTreeMap<String, Template>,
    /// The animations and conditions, compiled.
    pub derived: Derived,
    pub warnings: Vec<Problem>,
}

fn error(file: &str, key: String, message: String, line: Option<usize>) -> Problem {
    Problem { file: file.into(), key, message, line, warning: false }
}

/// The tree of a file; a missing file is an empty one.
fn tree(candidate: &Candidate, file: &str, problems: &mut Vec<Problem>) -> Value {
    match candidate.text(file).map(format::parse) {
        Some(Ok(tree)) => tree,
        Some(Err(e)) => {
            problems.push(error(file, e.key, e.message, e.line));
            Value::Object(Map::new())
        }
        None => Value::Object(Map::new()),
    }
}

/// `config.toml` alone, read strictly.
pub fn settings(candidate: &Candidate) -> Result<(Settings, Vec<Problem>), Vec<Problem>> {
    let Some(text) = candidate.text(CONFIG) else { return Ok((Settings::default(), Vec::new())) };
    let (settings, mut problems) = read::<Settings>(CONFIG, text)?;
    let errors = settings.problems().into_iter().map(|(key, message)| error(CONFIG, key, message, None));
    problems.extend(errors);
    let (_, left_out) = settings.commands.registered();
    problems.extend(
        left_out.into_iter().map(|(key, message)| Problem { warning: true, ..error(CONFIG, key, message, None) }),
    );
    let placeholders = &settings.placeholders;
    let refresh = placeholders.refresh.keys().map(|name| (format!("placeholders.refresh.{name}"), name));
    let global = placeholders.global.iter().enumerate().map(|(i, name)| (format!("placeholders.global[{i}]"), name));
    for (key, name) in refresh.chain(global) {
        meaning::old_name(CONFIG, &key, name, &mut problems);
    }
    if problems.iter().any(|p| !p.warning) { Err(problems) } else { Ok((settings, problems)) }
}

/// Every check of the whole candidate; all problems when one is an error.
pub fn check(candidate: &Candidate, modules: &[Box<dyn Module>]) -> Result<Checked, Vec<Problem>> {
    let mut problems = Vec::new();
    let settings = match settings(candidate) {
        Ok((settings, warnings)) => {
            problems.extend(warnings);
            settings
        }
        Err(found) => {
            problems.extend(found);
            Settings::default()
        }
    };
    for file in candidate.names().filter(|file| file.starts_with(MESSAGES)) {
        tree(candidate, file, &mut problems);
    }
    let animations = tree(candidate, animation::FILE, &mut problems);
    let conditions = tree(candidate, condition::FILE, &mut problems);
    let tables = |tree: &Value| tree.as_object().map(|map| map.keys().cloned().collect()).unwrap_or_default();
    let images = candidate.images().clone();
    // Without an address of the pack, images show nothing; a name that is gone keeps its character in the
    // data folder and none here.
    let glyphs = if settings.resource_pack.url.trim().is_empty() {
        BTreeMap::new()
    } else {
        let (mut glyphs, warnings) = pack::assign(candidate.glyphs(), images.iter().map(String::as_str));
        problems.extend(
            warnings
                .into_iter()
                .map(|message| Problem { warning: true, ..error("images/", String::new(), message, None) }),
        );
        glyphs.retain(|name, _| images.contains(name));
        glyphs
    };
    let names = Names { animations: tables(&animations), conditions: tables(&conditions), images, glyphs };
    let mut derived = derived::read(&animations, &conditions, &names, &mut problems);
    let mut sections = Vec::new();
    let mut templates = BTreeMap::new();
    // The switch of a feature is named like its file: `tablist` for `tablist.toml`.
    let features = serde_json::to_value(&settings.features).unwrap_or_default();
    let on = |file: &str| {
        let name = file.strip_suffix(".toml").unwrap_or(file);
        !candidate.is_off(file) && features.get(name).and_then(Value::as_bool).unwrap_or(true)
    };
    for module in modules {
        let Some(file) = module.file().filter(|file| on(file)) else {
            sections.push(Value::Null);
            continue;
        };
        let section = tree(candidate, file, &mut problems);
        for (key, source) in module.templates(&section) {
            if let Some(template) = meaning::template(file, &key, &source, &names, &mut problems) {
                let still_below_ms = module.still_below_ms(&key);
                if module.slow(&key) {
                    meaning::fast(file, &key, &template, &derived, &settings, still_below_ms, &mut problems);
                } else if module.each_viewer(&key) {
                    meaning::frames(file, &key, &template, &derived, still_below_ms, &mut problems);
                }
                templates.insert(source, template);
            }
        }
        for (key, when) in module.when(&section) {
            if let Some(condition) = condition::when(file, &key, &when, &names, &mut problems) {
                derived.add_condition(when, condition);
            }
        }
        problems.extend(module.check(&section));
        sections.push(section);
    }
    if problems.iter().any(|p| !p.warning) {
        return Err(problems);
    }
    Ok(Checked { settings, sections, templates, derived, warnings: problems })
}

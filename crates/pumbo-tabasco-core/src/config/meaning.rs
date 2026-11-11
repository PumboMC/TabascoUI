//! What the texts of a candidate mean, apart from their format: every template
//! compiles, its tags keep to the rules of the client, and what it refers to
//! exists.

use std::collections::BTreeSet;

use super::read::Problem;
use crate::template::{Reference, Template, compile};
use crate::text::{codes, sanitize};

/// What templates may refer to: the tables of `animations.toml` and
/// `conditions.toml`, and the images.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    pub animations: BTreeSet<String>,
    pub conditions: BTreeSet<String>,
    pub images: BTreeSet<String>,
}

/// Compiles the template at `key` of `file`; what is wrong goes to `problems`.
pub fn template(file: &str, key: &str, source: &str, names: &Names, problems: &mut Vec<Problem>) -> Option<Template> {
    let problem =
        |message: String, warning: bool| Problem { file: file.into(), key: key.into(), message, line: None, warning };
    let compiled = match compile(source) {
        Ok(compiled) => compiled,
        Err(why) => {
            problems.push(problem(why, false));
            return None;
        }
    };
    problems.extend(compiled.warnings.into_iter().map(|warning| problem(warning, true)));
    let (_, rejected) = sanitize(&codes::to_tags(source).0);
    problems.extend(
        rejected
            .into_iter()
            .map(|tag| problem(format!("{tag} breaks a rule of the client and shows as written"), true)),
    );
    for reference in compiled.template.references() {
        let (known, what, name, place) = match reference {
            Reference::Animation(name) => (&names.animations, "animation", name, "animations.toml"),
            Reference::Condition(name) => (&names.conditions, "condition", name, "conditions.toml"),
            Reference::Image(name) => (&names.images, "image", name, "images/"),
        };
        if !known.contains(name) {
            problems.push(problem(format!("there is no {what} `{name}` in {place}"), false));
        }
    }
    Some(compiled.template)
}

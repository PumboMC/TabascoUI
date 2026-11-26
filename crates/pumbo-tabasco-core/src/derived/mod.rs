//! Values made of other values (`ARCHITEKTURA` §3.5). An animation shows its
//! frames in turn, in step for every player. A frame is a template like any
//! other: the values in it are watched and asked with the text that shows it,
//! and the text waits for them as for its own.

pub mod animation;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

pub use self::animation::Animation;
use crate::api::values::Placeholder;
use crate::config::meaning::Names;
use crate::config::read::Problem;
use crate::template::{Ask, Fill, Reference, Template};

/// The animations of the running configuration, compiled.
#[derive(Debug, Default)]
pub struct Derived {
    animations: BTreeMap<String, Animation>,
}

/// What the renders of a template need, its references followed.
#[derive(Debug, Clone, Default)]
pub struct Needs {
    /// Values, each with whether it is quiet.
    pub values: Vec<(Placeholder, bool)>,
    /// The animations whose frames it shows: a new frame renders it again.
    pub animations: BTreeSet<String>,
}

impl Derived {
    /// What the renders of `template` need. Its own values are quiet when
    /// `quiet` is set; `{prefix}` and `{suffix}` always are.
    pub fn needs(&self, template: &Template, quiet: bool, needs: &mut Needs) {
        let values = template.placeholders().map(|p| (p, quiet)).chain(template.soft().map(|p| (p, true)));
        for (placeholder, quiet) in values {
            if !needs.values.iter().any(|(p, q)| p == placeholder && *q == quiet) {
                needs.values.push((placeholder.clone(), quiet));
            }
        }
        for reference in template.references() {
            if let Reference::Animation(name) = reference
                && needs.animations.insert(name.to_string())
            {
                for frame in self.animations.get(name).into_iter().flat_map(Animation::frames) {
                    self.needs(frame, quiet, needs);
                }
            }
        }
    }

    /// `template` filled for one render, or `None` while a value is pending:
    /// `value` tells what is known of a placeholder, and an animation shows
    /// its frame of `now_ms`.
    pub fn fill(
        &self,
        template: &Template,
        slots: &[(&str, &str)],
        keep: bool,
        now_ms: u64,
        value: &dyn Fn(&Placeholder) -> Fill,
    ) -> Option<String> {
        template.fill(slots, keep, |ask| match ask {
            Ask::Value(placeholder) => value(placeholder),
            Ask::Animation(name) => match self.animations.get(name).and_then(|a| a.frame(now_ms)) {
                Some(frame) => self.fill(frame, slots, keep, now_ms, value).map_or(Fill::Pending, Fill::Value),
                None => Fill::Unresolved,
            },
            Ask::Condition(_) => Fill::Unresolved,
        })
    }

    /// The animations whose frame at `now_ms` is another one than at `before_ms`.
    pub fn moved(&self, before_ms: u64, now_ms: u64) -> BTreeSet<&str> {
        let moved = self.animations.iter().filter(|(_, a)| a.index(before_ms) != a.index(now_ms));
        moved.map(|(name, _)| name.as_str()).collect()
    }

    /// The references of the texts of an animation.
    fn edges(&self, from: Reference<'_>) -> Vec<Reference<'_>> {
        match from {
            Reference::Animation(name) => self
                .animations
                .get(name)
                .into_iter()
                .flat_map(Animation::frames)
                .flat_map(Template::references)
                .collect(),
            Reference::Condition(_) | Reference::Image(_) => Vec::new(),
        }
    }

    /// A way from `start` through references back to it.
    fn cycle<'a>(&'a self, start: Reference<'a>) -> Option<Vec<Reference<'a>>> {
        let (mut ways, mut seen) = (vec![vec![start]], vec![start]);
        while let Some(way) = ways.pop() {
            let Some(last) = way.last().copied() else { continue };
            for next in self.edges(last) {
                let longer: Vec<Reference<'a>> = way.iter().copied().chain([next]).collect();
                if next == start {
                    return Some(longer);
                }
                if !seen.contains(&next) {
                    seen.push(next);
                    ways.push(longer);
                }
            }
        }
        None
    }
}

fn written(reference: Reference<'_>) -> String {
    match reference {
        Reference::Animation(name) => format!("%animation:{name}%"),
        Reference::Condition(name) => format!("%condition:{name}%"),
        Reference::Image(name) => format!("<img:{name}>"),
    }
}

/// `animations.toml` read and compiled; what is wrong goes to `problems`. A
/// text that shows itself through its references would never end.
pub fn read(animations: &Value, names: &Names, problems: &mut Vec<Problem>) -> Derived {
    let derived = Derived { animations: animation::read(animations, names, problems) };
    for name in derived.animations.keys() {
        if let Some(way) = derived.cycle(Reference::Animation(name)) {
            let way: Vec<String> = way.into_iter().map(written).collect();
            let message = format!("{}: a text that shows itself never ends", way.join(" → "));
            problems.push(Problem {
                file: animation::FILE.into(),
                key: name.clone(),
                message,
                line: None,
                warning: false,
            });
        }
    }
    derived
}

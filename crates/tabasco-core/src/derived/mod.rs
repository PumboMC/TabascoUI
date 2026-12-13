//! Values made of other values. An animation shows its
//! frames in turn, in step for every player; a condition shows the text of
//! its first case that holds by the values and permissions of a player.
//! Frames, sides of expressions and the texts of a condition are templates
//! like any other: the values in them are watched and asked with the text
//! that shows them, and the text waits for them as for its own. Where a
//! text stands still, an animation faster than the place allows shows its
//! rest text.

pub mod animation;
pub mod condition;
mod when;

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

pub use self::animation::Animation;
pub use self::condition::Condition;
use self::condition::Picked;
use crate::api::values::Placeholder;
use crate::config::meaning::Names;
use crate::config::read::Problem;
use crate::template::{Ask, Fill, Reference, Template};
use crate::values;

/// The animations and conditions of the running configuration, compiled,
/// and the images rank texts may show.
#[derive(Debug, Default)]
pub struct Derived {
    animations: BTreeMap<String, Animation>,
    conditions: BTreeMap<String, Condition>,
    /// The animations whose frame the fills since [`Derived::take_shown`]
    /// showed, as bits.
    shown: std::cell::Cell<u64>,
    /// The images of `images/`, and the character of each while the pack has an address.
    images: BTreeSet<String>,
    glyphs: BTreeMap<String, char>,
    /// Images rank texts showed since [`Derived::take_missing`] that `images/` does not have.
    missing: std::cell::RefCell<BTreeSet<String>>,
}

/// What the renders of a template need, its references followed.
#[derive(Debug, Clone, Default)]
pub struct Needs {
    /// Values, each with whether it is quiet.
    pub values: Vec<(Placeholder, bool)>,
    /// The animations whose frames it shows: a new frame renders it again.
    pub animations: BTreeSet<String>,
    /// The conditions it shows.
    pub conditions: BTreeSet<String>,
    /// The gradients that move in it, as written, each with its step.
    pub motions: BTreeSet<(String, u64)>,
    /// It shows `{name}`.
    pub viewer_name: bool,
    /// The animations that show their rest text in it.
    resting: BTreeSet<String>,
}

/// When a text is rendered and how much of its motion shows: an animation
/// faster than `still_below_ms` shows its rest text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub now_ms: u64,
    pub still_below_ms: u64,
}

impl Needs {
    fn add(&mut self, placeholder: &Placeholder, quiet: bool) {
        if !self.values.iter().any(|(p, q)| p == placeholder && *q == quiet) {
            self.values.push((placeholder.clone(), quiet));
        }
    }
}

impl Derived {
    /// What the renders of `template` need where animations and gradients
    /// faster than `still_below_ms` stand still: such an animation needs only
    /// its rest text. Its own values are quiet when `quiet` is set;
    /// `{prefix}`, `{suffix}` and permissions always are.
    pub fn needs(&self, template: &Template, quiet: bool, still_below_ms: u64, needs: &mut Needs) {
        template.placeholders().for_each(|p| needs.add(p, quiet));
        template.soft().for_each(|p| needs.add(p, true));
        needs.viewer_name |= template.slots().any(|slot| slot == "name");
        needs.motions.extend(template.motions().filter(|(_, step_ms)| *step_ms >= still_below_ms).cloned());
        for reference in template.references() {
            match reference {
                Reference::Animation(name) => match self.animations.get(name) {
                    Some(animation) if animation.interval_ms() < still_below_ms => {
                        if needs.resting.insert(name.to_string()) {
                            self.needs(animation.rest(), quiet, still_below_ms, needs);
                        }
                    }
                    animation => {
                        if needs.animations.insert(name.to_string()) {
                            for text in animation.into_iter().flat_map(Animation::texts) {
                                self.needs(text, quiet, still_below_ms, needs);
                            }
                        }
                    }
                },
                Reference::Condition(name) if needs.conditions.insert(name.to_string()) => {
                    let Some(condition) = self.conditions.get(name) else { continue };
                    condition.permissions().for_each(|node| needs.add(&values::permission(node), true));
                    for text in condition.texts() {
                        self.needs(text, quiet, still_below_ms, needs);
                    }
                }
                _ => {}
            }
        }
    }

    /// `template` filled for one render, or `None` while a value is pending:
    /// `value` tells what is known of a placeholder, an animation shows its
    /// frame at `at`, or its rest text where it stands still, a condition the
    /// text of its outcome.
    pub fn fill(
        &self,
        template: &Template,
        slots: &[(&str, &str)],
        keep: bool,
        at: Moment,
        value: &dyn Fn(&Placeholder) -> Fill,
    ) -> Option<String> {
        let shown = |text: &Template| self.fill(text, slots, keep, at, value).map_or(Fill::Pending, Fill::Value);
        template.fill(slots, keep, |ask| match ask {
            Ask::Value(placeholder) => value(placeholder),
            Ask::Animation(name) => match self.animations.get(name) {
                Some(animation) if animation.interval_ms() < at.still_below_ms => shown(animation.rest()),
                Some(animation) => {
                    self.shown.set(self.shown.get() | animation.bit());
                    shown(animation.frame(at.now_ms))
                }
                None => Fill::Unresolved,
            },
            Ask::Condition(name) => match self.pick(name, slots, keep, at, value) {
                Some((condition, picked)) => condition.text(picked).map_or(Fill::Pending, shown),
                None => Fill::Unresolved,
            },
            Ask::Image(name) => self.image(name),
        })
    }

    /// An image a rank text shows: its glyph, or nothing while the pack has
    /// no address. An image `images/` does not have shows nothing either and
    /// waits for [`Derived::take_missing`]: a reload cannot see it, since the
    /// value comes while the server runs.
    fn image(&self, name: &str) -> Fill {
        if let Some(glyph) = self.glyphs.get(name) {
            return Fill::Value(crate::pack::glyph_markup(*glyph));
        }
        if !self.images.contains(name) {
            self.missing.borrow_mut().insert(name.to_string());
        }
        Fill::Unresolved
    }

    /// The images rank texts showed since the last call that `images/` does
    /// not have.
    pub fn take_missing(&self) -> BTreeSet<String> {
        self.missing.take()
    }

    /// Condition `name` and its outcome for one render; `None` without such
    /// a condition. The sides of its expressions are compared as a player
    /// reads them.
    fn pick(
        &self,
        name: &str,
        slots: &[(&str, &str)],
        keep: bool,
        at: Moment,
        value: &dyn Fn(&Placeholder) -> Fill,
    ) -> Option<(&Condition, Picked)> {
        let side = |text: &Template| {
            let markup = self.fill(text, slots, keep, at, value)?;
            Some(pumbo_text::parse_mini(&crate::text::gradient::expand(&markup)).plain_text().trim().to_string())
        };
        let allowed = |node: &str| match value(&values::permission(node)) {
            Fill::Value(answer) => Some(answer == "true"),
            Fill::Unresolved => Some(false),
            Fill::Pending => None,
        };
        let condition = self.conditions.get(name)?;
        Some((condition, condition.pick(side, allowed)))
    }

    /// Whether condition `name` holds for one render, which is when one of
    /// its cases does; `Some(None)` while a value is pending, `None` without
    /// such a condition.
    pub fn holds(
        &self,
        name: &str,
        slots: &[(&str, &str)],
        keep: bool,
        at: Moment,
        value: &dyn Fn(&Placeholder) -> Fill,
    ) -> Option<Option<bool>> {
        Some(match self.pick(name, slots, keep, at, value)?.1 {
            Picked::Pending => None,
            Picked::Case(_) => Some(true),
            Picked::Else => Some(false),
        })
    }

    pub fn animation(&self, name: &str) -> Option<&Animation> {
        self.animations.get(name)
    }

    /// Adds a condition a `when` writes in one line, under its text.
    pub fn add_condition(&mut self, text: String, condition: Condition) {
        self.conditions.insert(text, condition);
    }

    /// The animations the fills since the last call showed, as bits
    /// ([`Animation::bit`]); none from now on.
    pub fn take_shown(&self) -> u64 {
        self.shown.replace(0)
    }

    /// [`Derived::moved`] as bits.
    pub fn moved_bits(&self, before_ms: u64, now_ms: u64) -> u64 {
        let moved = self.animations.values().filter(|a| a.index(before_ms) != a.index(now_ms));
        moved.fold(0, |bits, a| bits | a.bit())
    }

    /// The animations whose frame at `now_ms` is another one than at `before_ms`.
    pub fn moved(&self, before_ms: u64, now_ms: u64) -> BTreeSet<&str> {
        let moved = self.animations.iter().filter(|(_, a)| a.index(before_ms) != a.index(now_ms));
        moved.map(|(name, _)| name.as_str()).collect()
    }

    /// The references of the texts of an animation or a condition.
    fn edges(&self, from: Reference<'_>) -> Vec<Reference<'_>> {
        let texts: Vec<&Template> = match from {
            Reference::Animation(name) => self.animations.get(name).into_iter().flat_map(Animation::texts).collect(),
            Reference::Condition(name) => self.conditions.get(name).into_iter().flat_map(Condition::texts).collect(),
            Reference::Image(_) => Vec::new(),
        };
        texts.into_iter().flat_map(Template::references).collect()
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

/// `animations.toml` and `conditions.toml` read and compiled; what is wrong
/// goes to `problems`. A text that shows itself through its references would
/// never end.
pub fn read(animations: &Value, conditions: &Value, names: &Names, problems: &mut Vec<Problem>) -> Derived {
    let animations = animation::read(animations, names, problems);
    let conditions = condition::read(conditions, names, problems);
    let (images, glyphs) = (names.images.clone(), names.glyphs.clone());
    let derived = Derived { animations, conditions, images, glyphs, ..Derived::default() };
    let animations = derived.animations.keys().map(|name| (animation::FILE, name, Reference::Animation(name)));
    let conditions = derived.conditions.keys().map(|name| (condition::FILE, name, Reference::Condition(name)));
    for (file, name, start) in animations.chain(conditions) {
        if let Some(way) = derived.cycle(start) {
            let way: Vec<String> = way.into_iter().map(written).collect();
            let message = format!("{}: a text that shows itself never ends", way.join(" → "));
            problems.push(Problem { file: file.into(), key: name.clone(), message, line: None, warning: false });
        }
    }
    derived
}

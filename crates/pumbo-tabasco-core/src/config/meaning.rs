//! What the texts of a candidate mean, apart from their format: every template
//! compiles, its tags keep to the rules of the client, and what it refers to
//! exists; a text that reaches many players with each change does not change
//! often.

use std::collections::BTreeSet;

use super::read::Problem;
use super::types::Settings;
use crate::derived::{Derived, Needs};
use crate::template::{Reference, Template, compile};
use crate::text::{codes, sanitize};
use crate::values;

/// A text that reaches many players with each change changes at most this
/// often without a warning (`ARCHITEKTURA` §3.5).
pub const CALM_MS: u64 = 5_000;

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

/// `when` at `key` names a condition of `conditions.toml`; empty always holds.
pub fn when(file: &str, key: &str, name: &str, names: &Names, problems: &mut Vec<Problem>) {
    if !name.is_empty() && !names.conditions.contains(name) {
        let message = format!("there is no condition `{name}` in conditions.toml");
        problems.push(Problem { file: file.into(), key: key.into(), message, line: None, warning: false });
    }
}

/// A warning for a text at `key` that goes to many players with each change
/// when an animation or a placeholder in it changes more often than every
/// 5 s.
pub fn fast(
    file: &str,
    key: &str,
    template: &Template,
    derived: &Derived,
    settings: &Settings,
    problems: &mut Vec<Problem>,
) {
    let mut needs = Needs::default();
    derived.needs(template, false, &mut needs);
    let animations = needs.animations.iter().filter_map(|name| {
        let every = derived.animation(name)?.interval_ms();
        (every < CALM_MS).then(|| format!("%animation:{name}% every {every} ms"))
    });
    let values = needs.values.iter().filter_map(|(p, _)| {
        let every = values::interval_ms(settings, p);
        (every < CALM_MS).then(|| format!("{} every {every} ms", p.written()))
    });
    let fast: BTreeSet<String> = animations.chain(values).collect();
    if !fast.is_empty() {
        let fast: Vec<String> = fast.into_iter().collect();
        let message = format!(
            "{} change this text more often than every 5 s, and each change goes to every player who sees it",
            fast.join(", ")
        );
        problems.push(Problem { file: file.into(), key: key.into(), message, line: None, warning: true });
    }
}

#[cfg(test)]
mod tests {
    use crate::api::Caps;
    use crate::api::config::Candidate;
    use crate::engine::Core;
    use crate::modules::tablist::Tablist;

    /// The warnings of a commit with `name` and `header` in `tablist.toml`.
    fn warnings(name: &str, header: &str, config: &str) -> Vec<String> {
        let tablist = format!("header = [\"{header}\"]\nfooter = []\nname = \"{name}\"\nsort-by = \"\"\n");
        let animations = "[wave]\ninterval-ms = 300\nframes = [\"a\", \"b\"]\n";
        let files = [("tablist.toml", tablist.as_str()), ("animations.toml", animations), ("config.toml", config)];
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let candidate = Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())));
        let summary = core.commit(candidate).expect("a warning is no error");
        summary.warnings.into_iter().map(|w| format!("{}: {}", w.key, w.message)).collect()
    }

    #[test]
    fn fast_text_in_a_name_warns() {
        let fast = warnings("%animation:wave%{name}", "", "");
        assert!(
            fast.len() == 1 && fast.iter().all(|w| w.starts_with("name: ") && w.contains("%animation:wave%")),
            "{fast:?}"
        );
        let fast = warnings("%server_online% {name}", "", "");
        assert!(
            fast.len() == 1 && fast.iter().all(|w| w.contains("%server_online%") && w.contains("1000 ms")),
            "{fast:?}"
        );
        // Ranks and ping every 5 s, a header, a placeholder asked less often: calm.
        let calm = warnings("{prefix}{name}{suffix} %player_ping%", "%animation:wave% %server_online%", "");
        assert_eq!(calm, Vec::<String>::new());
        assert_eq!(
            warnings("%clan_tag% {name}", "", "[placeholders.refresh]\nclan_tag = 10000\n"),
            Vec::<String>::new()
        );
    }
}

//! The settings of `config.toml`. Each type has its defaults and a schema; the
//! doc comment of a field is the description of its key, for editors and for
//! the comments of the shipped file.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    /// The language of messages: `en` or `pl` (files in `lang/`).
    pub language: String,
    /// The features that run; each one has its own file next to this one.
    pub features: Features,
    /// Values of placeholders, from PumboPerms and PumpkinPIE.
    pub placeholders: Placeholders,
    /// Images in texts.
    pub resource_pack: ResourcePack,
    /// The names of the command.
    pub commands: Commands,
    /// Settings that most servers never change.
    pub advanced: Advanced,
    /// `[performance]`, the place of `max-ms-per-tick` before `[advanced]`: still read, with a warning, and
    /// neither in the shipped file nor in the schema.
    #[schemars(skip)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub performance: Option<Performance>,
    /// Keys for testing the plugin: neither in the shipped file nor in the schema.
    #[schemars(skip)]
    #[serde(skip_serializing_if = "DebugKeys::is_empty")]
    pub debug: DebugKeys,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "en".into(),
            features: Features::default(),
            placeholders: Placeholders::default(),
            resource_pack: ResourcePack::default(),
            commands: Commands::default(),
            advanced: Advanced::default(),
            performance: None,
            debug: DebugKeys::default(),
        }
    }
}

/// The command that always works; `commands.aliases` adds short names.
pub const COMMAND: &str = "tabasco";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct Commands {
    /// Short names of `/tabasco`, which always works; `[]` for none. A change applies after a server restart.
    pub aliases: Vec<String>,
}

impl Default for Commands {
    fn default() -> Self {
        Commands { aliases: vec!["ui".into()] }
    }
}

impl Commands {
    /// The short names to register, and a warning (key, message) for each one
    /// left out: not lowercase letters and digits, `/tabasco` itself, a
    /// second time, or a command of Pumpkin or of another Pumbo plugin.
    pub fn registered(&self) -> (Vec<String>, Vec<(String, String)>) {
        let mut names: Vec<String> = Vec::new();
        let mut warnings = Vec::new();
        for (i, name) in self.aliases.iter().enumerate() {
            let why = if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
                "is not lowercase letters and digits".to_string()
            } else if name == COMMAND {
                format!("is /{COMMAND} itself")
            } else if names.contains(name) {
                "is in the list twice".to_string()
            } else if let Some(owner) = owner(name) {
                format!("belongs to {owner}")
            } else {
                names.push(name.clone());
                continue;
            };
            warnings.push((format!("commands.aliases[{i}]"), format!("'{name}' {why}, left out; /{COMMAND} works")));
        }
        (names, warnings)
    }
}

/// Who else registers `name` on Pumpkin: Pumpkin or a Pumbo plugin. Commands of
/// other plugins Pumpkin does not tell.
fn owner(name: &str) -> Option<&'static str> {
    use pumbo_common::pumpkin::{COMMAND_NODES, UNGUARDED_ALIASES, pumbo_command_owner};
    let node = format!("minecraft:command.{name}");
    let builtin = COMMAND_NODES.contains(&node.as_str()) || UNGUARDED_ALIASES.iter().any(|(alias, ..)| *alias == name);
    if builtin { Some("Pumpkin") } else { pumbo_command_owner(name) }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct Features {
    /// Header, footer, names and order in the player list (`tablist.toml`).
    pub tablist: bool,
    /// Prefix and suffix above heads (`nametags.toml`).
    pub nametags: bool,
    /// The scoreboard on the right of the screen (`scoreboard.toml`).
    pub scoreboard: bool,
    /// A line above the hotbar that stays on the screen (`actionbar.toml`).
    pub actionbar: bool,
    /// The format of chat lines (`chat.toml`).
    pub chat: bool,
}

impl Default for Features {
    fn default() -> Self {
        Features { tablist: true, nametags: true, scoreboard: true, actionbar: false, chat: true }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct Placeholders {
    /// How often a value is asked again, in milliseconds.
    pub refresh_ms: u32,
    /// Placeholders with one value for all players.
    pub global: Vec<String>,
    /// A placeholder nobody answers: `keep` shows it as written, `hide` shows nothing.
    pub unresolved: Unresolved,
    /// How often single placeholders are asked again, in milliseconds.
    pub refresh: BTreeMap<String, u32>,
}

impl Default for Placeholders {
    fn default() -> Self {
        // Ping and ranks change rarely; a new rank shows within 5 s.
        let slow = [
            "tabasco_ping",
            "pumboperms_prefix",
            "pumboperms_suffix",
            "pumboperms_weight",
            "pumboperms_rank",
            "pumboperms_group",
        ];
        Placeholders {
            refresh_ms: 1000,
            global: Vec::new(),
            unresolved: Unresolved::Keep,
            refresh: slow.into_iter().map(|name| (name.to_string(), 5000)).collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Unresolved {
    #[default]
    Keep,
    Hide,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct ResourcePack {
    /// Where you host `pack/tabasco.zip`; empty turns images off.
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct Advanced {
    /// How long TabascoUI may work in one tick, in milliseconds, from 1 to 10; the rest waits for the next tick.
    pub max_ms_per_tick: u32,
    /// After a world change, take the players of the old world out of the player list of the player who left
    /// it, which the server keeps showing; with `features.tablist` on.
    pub clean_stale_entries: bool,
}

impl Default for Advanced {
    fn default() -> Self {
        Advanced { max_ms_per_tick: 2, clean_stale_entries: false }
    }
}

/// `[performance]` of a file written before `[advanced]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct Performance {
    pub max_ms_per_tick: u32,
}

impl Default for Performance {
    fn default() -> Self {
        Performance { max_ms_per_tick: Advanced::default().max_ms_per_tick }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct DebugKeys {
    /// Work per run of the tick task in microseconds, in place of
    /// `performance.max-ms-per-tick`: a small value builds up a backlog on
    /// purpose, as `tools/tabasco-live/scenarios/lw2.py` does.
    pub max_us_per_tick: Option<u32>,
}

impl DebugKeys {
    fn is_empty(&self) -> bool {
        *self == DebugKeys::default()
    }
}

/// An animation of `animations.toml`: texts shown in turn, the same one for
/// every player at the same time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct AnimationConfig {
    /// How long one frame shows, in milliseconds; at least 50. Without it 1000, and 250 for `scroll`.
    pub interval_ms: Option<u32>,
    /// The texts, one after another; each takes placeholders like any text, and `{1..9}` in one makes a frame for
    /// each number.
    pub frames: Vec<String>,
    /// After the last frame the animation shows `rest` this long, in milliseconds, then starts again.
    pub pause_ms: u32,
    /// The text while the animation stands: in its pause, in a chat line, and above heads when it is faster than a
    /// second. Without it the first frame.
    pub rest: Option<String>,
    /// A plain text that moves through a window of `width` characters, in place of `frames`.
    pub scroll: Option<String>,
    /// The width of the window of `scroll`, in characters.
    pub width: Option<u32>,
    /// Spaces between the end of the scrolled text and its start.
    pub gap: u32,
}

impl Default for AnimationConfig {
    fn default() -> Self {
        AnimationConfig {
            interval_ms: None,
            frames: Vec::new(),
            pause_ms: 0,
            rest: None,
            scroll: None,
            width: None,
            gap: 2,
        }
    }
}

/// A condition of `conditions.toml`: expressions about values and
/// permissions, and a text for each outcome. A table takes `conditions`,
/// `type`, `true` and `false`, or `cases` and `else`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct ConditionConfig {
    /// Expressions about values and permissions: `%tabasco_ping%>=150`, `%tabasco_world%=the_end`,
    /// `permission:tabasco:vip`.
    pub conditions: Vec<String>,
    /// `AND`: every expression has to hold; `OR`: one of them.
    #[serde(rename = "type")]
    pub kind: String,
    /// The text while the condition holds.
    #[serde(rename = "true")]
    pub if_true: String,
    /// The text while it does not.
    #[serde(rename = "false")]
    pub if_false: String,
    /// In place of the keys above, outcomes checked from the top: the first case whose `if` holds shows its text.
    pub cases: Vec<Case>,
    /// The text while no case holds.
    #[serde(rename = "else")]
    pub otherwise: String,
}

impl Default for ConditionConfig {
    fn default() -> Self {
        ConditionConfig {
            conditions: Vec::new(),
            kind: "AND".into(),
            if_true: "true".into(),
            if_false: "false".into(),
            cases: Vec::new(),
            otherwise: String::new(),
        }
    }
}

/// A case of a condition.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Case {
    /// One expression, or a list of expressions that all have to hold.
    #[serde(rename = "if")]
    pub when: OneOrMany,
    /// The text while this case is the first one that holds.
    pub show: String,
}

/// One text, or a list of texts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged, expecting = "a text or a list of texts")]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl Default for OneOrMany {
    fn default() -> Self {
        OneOrMany::Many(Vec::new())
    }
}

impl OneOrMany {
    /// The texts in their order.
    pub fn list(&self) -> Vec<&str> {
        match self {
            OneOrMany::One(one) => vec![one.as_str()],
            OneOrMany::Many(many) => many.iter().map(String::as_str).collect(),
        }
    }
}

impl Placeholders {
    /// A placeholder nobody answers shows as written.
    pub fn keep(&self) -> bool {
        self.unresolved == Unresolved::Keep
    }
}

/// A placeholder is asked at most once per tick, and a frame shows at least that long.
pub const MIN_REFRESH_MS: u32 = 50;

impl Settings {
    /// The work of one run of the tick task, in microseconds.
    pub fn tick_budget_us(&self) -> u32 {
        self.debug.max_us_per_tick.unwrap_or_else(|| self.max_ms_per_tick().saturating_mul(1_000))
    }

    /// `advanced.max-ms-per-tick`, or `performance.max-ms-per-tick` while a file still has that one.
    pub fn max_ms_per_tick(&self) -> u32 {
        self.performance.as_ref().map_or(self.advanced.max_ms_per_tick, |p| p.max_ms_per_tick)
    }

    /// Keys in the place they had before `[advanced]`, each with what to do; they still apply.
    pub fn moved(&self) -> Vec<(String, String)> {
        if self.performance.is_none() {
            return Vec::new();
        }
        let message = "[performance] is [advanced] now: move max-ms-per-tick there; until then this value applies";
        vec![("performance.max-ms-per-tick".into(), message.into())]
    }

    /// Values out of their range: the key and what it takes.
    pub fn problems(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if !matches!(self.language.as_str(), "en" | "pl") {
            out.push(("language".into(), "en or pl".into()));
        }
        let budgets = [
            ("advanced", Some(self.advanced.max_ms_per_tick)),
            ("performance", self.performance.as_ref().map(|p| p.max_ms_per_tick)),
        ];
        for (table, ms) in budgets {
            if ms.is_some_and(|ms| !(1..=10).contains(&ms)) {
                out.push((format!("{table}.max-ms-per-tick"), "a number from 1 to 10".into()));
            }
        }
        if self.debug.max_us_per_tick.is_some_and(|us| !(1..=10_000).contains(&us)) {
            out.push(("debug.max-us-per-tick".into(), "a number from 1 to 10000".into()));
        }
        let refresh = self.placeholders.refresh.iter().map(|(name, ms)| (format!("placeholders.refresh.{name}"), *ms));
        for (key, ms) in
            std::iter::once(("placeholders.refresh-ms".to_string(), self.placeholders.refresh_ms)).chain(refresh)
        {
            if ms < MIN_REFRESH_MS {
                out.push((key, format!("at least {MIN_REFRESH_MS} ms")));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        let defaults = Settings::default();
        assert_eq!(defaults.problems(), Vec::<(String, String)>::new());
        // The defaults stay the same through their own tree.
        let tree = serde_json::to_value(&defaults).expect("a tree");
        assert_eq!(serde_json::from_value::<Settings>(tree).expect("settings"), defaults);
        let wrong =
            Settings { advanced: Advanced { max_ms_per_tick: 0, ..Advanced::default() }, ..Settings::default() };
        assert_eq!(wrong.problems().first().map(|(key, _)| key.as_str()), Some("advanced.max-ms-per-tick"));
    }

    /// `max-ms-per-tick` under `[performance]`, where it stood before `[advanced]`, still applies, with a
    /// warning that names the new place; under `[advanced]` it applies without one.
    #[test]
    fn budget_under_performance_still_applies_with_a_warning() {
        let settings = |text: &str| {
            let candidate = crate::config::candidate::Candidate::from_texts([("config.toml".into(), text.into())]);
            crate::config::commit::settings(&candidate)
        };
        let (new, warnings) = settings("[advanced]\nmax-ms-per-tick = 4\n").expect("no error");
        assert_eq!((new.max_ms_per_tick(), new.tick_budget_us(), warnings), (4, 4_000, Vec::new()));
        let (old, warnings) = settings("[performance]\nmax-ms-per-tick = 5\n").expect("a warning only");
        assert_eq!((old.max_ms_per_tick(), old.tick_budget_us()), (5, 5_000));
        let warned: Vec<(&str, bool)> = warnings.iter().map(|w| (w.key.as_str(), w.warning)).collect();
        assert_eq!(warned, [("performance.max-ms-per-tick", true)]);
        assert!(warnings.iter().all(|w| w.message.contains("[advanced]")), "{warnings:?}");
        // Out of its range there, it is an error like in its new place.
        let refused = settings("[performance]\nmax-ms-per-tick = 0\n").expect_err("out of range");
        assert!(refused.iter().any(|p| p.key == "performance.max-ms-per-tick" && !p.warning), "{refused:?}");
    }

    #[test]
    fn unknown_language_is_refused() {
        let german = Settings { language: "de".into(), ..Settings::default() };
        assert_eq!(german.problems(), [("language".to_string(), "en or pl".to_string())]);
        assert_eq!(Settings { language: "pl".into(), ..Settings::default() }.problems(), Vec::new());
    }

    #[test]
    fn aliases_are_checked() {
        let given = ["tab", "Tab", "tabasco", "tab", "", "ban", "pf", "t2"];
        let (names, warnings) = Commands { aliases: given.map(String::from).to_vec() }.registered();
        assert_eq!(names, ["tab", "t2"]);
        let warnings: Vec<String> = warnings.into_iter().map(|(key, message)| format!("{key}: {message}")).collect();
        assert_eq!(
            warnings,
            [
                "commands.aliases[1]: 'Tab' is not lowercase letters and digits, left out; /tabasco works",
                "commands.aliases[2]: 'tabasco' is /tabasco itself, left out; /tabasco works",
                "commands.aliases[3]: 'tab' is in the list twice, left out; /tabasco works",
                "commands.aliases[4]: '' is not lowercase letters and digits, left out; /tabasco works",
                "commands.aliases[5]: 'ban' belongs to Pumpkin, left out; /tabasco works",
                "commands.aliases[6]: 'pf' belongs to PumboFilter, left out; /tabasco works",
            ]
        );
        assert_eq!(Commands::default().registered(), (vec!["ui".to_string()], Vec::new()));
        assert_eq!(Commands { aliases: Vec::new() }.registered(), (Vec::new(), Vec::new()));
        // A name left out is a warning: the rest of config.toml applies.
        let candidate = crate::config::candidate::Candidate::from_texts([(
            "config.toml".to_string(),
            "language = \"pl\"\n[commands]\naliases = [\"Tab\"]\n".to_string(),
        )]);
        let (settings, problems) = crate::config::commit::settings(&candidate).expect("warnings only");
        assert_eq!(settings.language, "pl");
        assert_eq!(
            problems.iter().map(|p| (p.key.as_str(), p.warning)).collect::<Vec<_>>(),
            [("commands.aliases[0]", true)]
        );
    }

    #[test]
    fn bossbar_key_is_an_unknown_key() {
        let read = crate::config::read::read::<Settings>("config.toml", "[features]\nbossbar = true\n");
        let (_, warnings) = read.expect("a warning only");
        assert_eq!(
            warnings.iter().map(|w| (w.key.as_str(), w.warning)).collect::<Vec<_>>(),
            [("features.bossbar", true)]
        );
    }
}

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
    /// How much work one tick may take.
    pub performance: Performance,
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
            performance: Performance::default(),
            debug: DebugKeys::default(),
        }
    }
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
    /// The format of chat lines (`chat.toml`).
    pub chat: bool,
}

impl Default for Features {
    fn default() -> Self {
        Features { tablist: true, nametags: true, scoreboard: true, chat: false }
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
        let slow = ["player_ping", "pumboperms_prefix", "pumboperms_suffix", "pumboperms_weight"];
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
    /// Where you host `pack/pumbotabasco.zip`; empty turns images off.
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct Performance {
    /// Work per tick in milliseconds, from 1 to 10; the rest waits for the next tick.
    pub max_ms_per_tick: u32,
}

impl Default for Performance {
    fn default() -> Self {
        Performance { max_ms_per_tick: 2 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct DebugKeys {
    /// Work per run of the tick task in microseconds, in place of
    /// `performance.max-ms-per-tick`: a small value builds up a backlog on
    /// purpose (the live check L-W2).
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
    /// How long one frame shows, in milliseconds; at least 50.
    pub interval_ms: u32,
    /// The texts, one after another; each takes placeholders like any text.
    pub frames: Vec<String>,
}

impl Default for AnimationConfig {
    fn default() -> Self {
        AnimationConfig { interval_ms: 1000, frames: Vec::new() }
    }
}

/// A condition of `conditions.toml`: expressions about values and
/// permissions, and a text for each outcome.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, rename_all = "kebab-case")]
pub struct ConditionConfig {
    /// Expressions that all have to hold: `%player_ping% >= 150`, `permission:pumbotabasco:vip`.
    pub all: Vec<String>,
    /// Expressions of which one has to hold, when there are any.
    pub any: Vec<String>,
    /// The text while the condition holds.
    pub yes: String,
    /// The text while it does not.
    pub no: String,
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
        self.debug.max_us_per_tick.unwrap_or_else(|| self.performance.max_ms_per_tick.saturating_mul(1_000))
    }

    /// Values out of their range: the key and what it takes.
    pub fn problems(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        if !matches!(self.language.as_str(), "en" | "pl") {
            out.push(("language".into(), "en or pl".into()));
        }
        if !(1..=10).contains(&self.performance.max_ms_per_tick) {
            out.push(("performance.max-ms-per-tick".into(), "a number from 1 to 10".into()));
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
        let wrong = Settings { performance: Performance { max_ms_per_tick: 0 }, ..Settings::default() };
        assert_eq!(wrong.problems().first().map(|(key, _)| key.as_str()), Some("performance.max-ms-per-tick"));
    }

    #[test]
    fn unknown_language_is_refused() {
        let german = Settings { language: "de".into(), ..Settings::default() };
        assert_eq!(german.problems(), [("language".to_string(), "en or pl".to_string())]);
        assert_eq!(Settings { language: "pl".into(), ..Settings::default() }.problems(), Vec::new());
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

    #[test]
    fn actionbar_key_is_an_unknown_key() {
        let read = crate::config::read::read::<Settings>("config.toml", "[features]\nactionbar = true\n");
        let (_, warnings) = read.expect("a warning only");
        assert_eq!(
            warnings.iter().map(|w| (w.key.as_str(), w.warning)).collect::<Vec<_>>(),
            [("features.actionbar", true)]
        );
    }
}

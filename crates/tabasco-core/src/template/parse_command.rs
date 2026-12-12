//! `/ui parse <player> <text>`: a text the way a player would see it, and the
//! placeholders nobody answered. The driver asks the sources once, outside the
//! table of values, so the command changes nothing the players see.

use super::{Fill, Template, compile};
use crate::api::values::{Placeholder, ValueReply, ValueRequest};
use crate::api::{PLAY, PlayerId, Text};
use crate::config::types::Settings;
use crate::derived::{Derived, Moment, Needs};
use crate::text::motion;
use crate::values;

/// A text of an admin with its questions for one player.
#[derive(Debug, Clone)]
pub struct Parse {
    template: Template,
    /// One question per value a render needs, in the order the text and
    /// then its animations and conditions name them.
    pub requests: Vec<ValueRequest>,
}

/// The questions for `text` as `player` would see it: what a render of it
/// needs, the frames of its animations and the texts and permissions of its
/// conditions too; an error when it does not compile.
pub fn parse_plan(text: &str, player: PlayerId, settings: &Settings, derived: &Derived) -> Result<Parse, String> {
    let template = compile(text)?.template;
    let mut needs = Needs::default();
    derived.needs(&template, false, PLAY, &mut needs);
    let mut requests: Vec<ValueRequest> = Vec::new();
    for (p, quiet) in needs.values {
        let player = values::key(settings, &p, Some(player)).player;
        if !requests.iter().any(|r| r.placeholder == p) {
            requests.push(ValueRequest { placeholder: p, player, quiet });
        }
    }
    Ok(Parse { template, requests })
}

impl Parse {
    /// The text with the answers to [`Parse::requests`], an animation in its
    /// frame of `now_ms`, a condition by those answers and `{name}` the nick
    /// `name`, and the placeholders nobody answered, as written; a quiet one
    /// (`{prefix}`, a permission) is not named.
    pub fn report(
        &self,
        replies: &[ValueReply],
        keep: bool,
        derived: &Derived,
        now_ms: u64,
        name: &str,
    ) -> (Option<Text>, Vec<String>) {
        let value = |p: &Placeholder| match self.requests.iter().position(|r| r.placeholder == *p) {
            Some(i) if let Some(ValueReply::Value(value)) = replies.get(i) => Fill::Value(value.clone()),
            _ => Fill::Unresolved,
        };
        let at = Moment { now_ms, still_below_ms: PLAY };
        let markup = derived.fill(&self.template, &[("name", name)], keep, at, &value);
        let markup = markup.map(|markup| motion::settle(&markup, now_ms, PLAY).0);
        let mut unresolved: Vec<String> = Vec::new();
        for (request, reply) in self.requests.iter().zip(replies) {
            let written = request.placeholder.written();
            if !request.quiet && !matches!(reply, ValueReply::Value(_)) && !unresolved.contains(&written) {
                unresolved.push(written);
            }
        }
        (markup.and_then(|m| Text::new(&m).ok()), unresolved)
    }
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;

    use super::*;
    use crate::api::{Edition, GameMode, Player};
    use crate::roster::Roster;

    fn alfa() -> PlayerId {
        let mut roster = Roster::default();
        roster.join(Player {
            uuid: Uuid(1),
            name: "Alfa".into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        })
    }

    #[test]
    fn plan_asks_each_placeholder_once() {
        let derived = Derived::default();
        let text = "%player_ping% %server_online% %player_ping%";
        let parse = parse_plan(text, alfa(), &Settings::default(), &derived).expect("compiles");
        let asked: Vec<(String, bool)> =
            parse.requests.iter().map(|r| (r.placeholder.written(), r.player.is_some())).collect();
        assert_eq!(asked, [("%player_ping%".into(), true), ("%server_online%".into(), false)]);
        let replies = [ValueReply::Value("7".into()), ValueReply::Unresolved];
        let (text, unresolved) = parse.report(&replies, true, &derived, 0, "Alfa");
        assert_eq!(text.map(|t| t.plain()).as_deref(), Some("7 %server_online% 7"));
        assert_eq!(unresolved, ["%server_online%"]);
        // `{name}` is the player the text is parsed for.
        let parse = parse_plan("Hi {name}", alfa(), &Settings::default(), &derived).expect("compiles");
        assert_eq!(parse.report(&[], true, &derived, 0, "Alfa").0.map(|t| t.plain()).as_deref(), Some("Hi Alfa"));
    }
}

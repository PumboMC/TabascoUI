//! `/pt parse <player> <text>`: a text the way a player would see it, and the
//! placeholders nobody answered. The driver asks the sources once, outside the
//! table of values, so the command changes nothing the players see.

use super::{Ask, Fill, Template, compile};
use crate::api::values::{ValueReply, ValueRequest};
use crate::api::{PlayerId, Text};
use crate::config::types::Settings;
use crate::values;

/// A text of an admin with its questions for one player.
#[derive(Debug, Clone)]
pub struct Parse {
    template: Template,
    /// One question per placeholder, in the order the text names them.
    pub requests: Vec<ValueRequest>,
}

/// The questions for `text` as `player` would see it; an error when it does not compile.
pub fn parse_plan(text: &str, player: PlayerId, settings: &Settings) -> Result<Parse, String> {
    let template = compile(text)?.template;
    let mut requests: Vec<ValueRequest> = Vec::new();
    for p in template.placeholders() {
        let player = values::key(settings, p, Some(player)).player;
        if !requests.iter().any(|r| r.placeholder == *p) {
            requests.push(ValueRequest { placeholder: p.clone(), player, quiet: false });
        }
    }
    Ok(Parse { template, requests })
}

impl Parse {
    /// The text with the answers to [`Parse::requests`], and the placeholders
    /// nobody answered, as written.
    pub fn report(&self, replies: &[ValueReply], keep: bool) -> (Option<Text>, Vec<String>) {
        let mut unresolved = Vec::new();
        let markup = self.template.fill(&[], keep, |ask| {
            let Ask::Value(p) = ask else { return Fill::Unresolved };
            let at = self.requests.iter().position(|r| r.placeholder == *p);
            match at.and_then(|i| replies.get(i)) {
                Some(ValueReply::Value(value)) => Fill::Value(value.clone()),
                _ => {
                    if !unresolved.contains(&p.written()) {
                        unresolved.push(p.written());
                    }
                    Fill::Unresolved
                }
            }
        });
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
        let parse =
            parse_plan("%player_ping% %server_online% %player_ping%", alfa(), &Settings::default()).expect("compiles");
        let asked: Vec<(String, bool)> =
            parse.requests.iter().map(|r| (r.placeholder.written(), r.player.is_some())).collect();
        assert_eq!(asked, [("%player_ping%".into(), true), ("%server_online%".into(), false)]);
        let (text, unresolved) = parse.report(&[ValueReply::Value("7".into()), ValueReply::Unresolved], true);
        assert_eq!(text.map(|t| t.plain()).as_deref(), Some("7 %server_online% 7"));
        assert_eq!(unresolved, ["%server_online%"]);
    }
}

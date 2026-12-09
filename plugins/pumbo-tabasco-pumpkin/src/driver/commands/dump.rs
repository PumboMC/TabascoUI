//! `/ui dump <player>`: what a player holds, next to the server.

use std::cell::RefCell;

use pumbo_common::command::Sub;
use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::style;
use pumbo_common::text::Args;

use super::{Run, online};
use crate::driver::dump::compare;
use crate::driver::host::Host;
use crate::driver::state::{State, with};

pub fn sub() -> Sub<Run> {
    Sub::new("dump", "dump", Run::Dump).usage("<player>", 1).description("dump-description").details("dump-details")
}

fn list(items: &[String]) -> String {
    if items.is_empty() { "-".into() } else { items.join(", ") }
}

pub fn reply(lang: &Lang, state: &RefCell<State>, host: &mut impl Host, name: &str) -> Text {
    let Some((uuid, nick)) = online(host, name) else {
        return style::error(lang, "command-player-not-found", &Args::new().arg(style::value(name)));
    };
    let held = with(state, host, |s| s.core.roster().id_of(uuid).and_then(|id| s.core.dump(id))).flatten();
    let Some(held) = held else {
        return style::error(lang, "command-player-not-found", &Args::new().arg(style::value(name)));
    };
    let teams: Vec<String> = held.teams.iter().map(|(team, _)| team.clone()).collect();
    let scoreboard = held.scoreboard.as_ref().map_or("-".into(), |(objective, lines)| format!("{objective} ({lines})"));
    let args = Args::new().arg(style::value(&nick)).arg(list(&teams)).arg(scoreboard);
    let mut text = style::info(lang, "dump-holds", &args);
    let (lost, extra) = compare(&held, host, uuid);
    if lost.is_empty() && extra.is_empty() {
        text.lines.extend(style::success(lang, "dump-same", &Args::new()).lines);
    }
    if !lost.is_empty() {
        text.lines.extend(style::warn(lang, "dump-lost", &Args::new().arg(list(&lost))).lines);
    }
    if !extra.is_empty() {
        text.lines.extend(style::warn(lang, "dump-extra", &Args::new().arg(list(&extra))).lines);
    }
    text
}

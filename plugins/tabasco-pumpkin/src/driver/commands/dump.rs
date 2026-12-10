//! `/ui dump <player>`: what a player holds, next to the server.

use std::cell::RefCell;

use pumbo_common::command::Sub;
use pumbo_common::lang::Lang;
use pumbo_common::rich::{Line, Segment, Text};
use pumbo_common::style;
use pumbo_common::text::{Args, Style};

use super::{Run, look, online};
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
    let ui = look::ui();
    let teams: Vec<String> = held.teams.iter().map(|(team, _)| team.clone()).collect();
    let scoreboard = held.scoreboard.as_ref().map_or("-".into(), |(objective, lines)| format!("{objective} ({lines})"));
    // A long list is cut at the edge of the chat; the hover has all of it.
    let all = list(&teams);
    let hover = Text::parse_with(&all, Style::colored(style::VALUE));
    let teams = Line::from(Segment::colored(all, style::VALUE).on_hover(hover));
    let title = lang.format("dump-title", &Args::new().arg(style::value(&nick)));
    let mut rows = vec![
        ui.field(&lang.get("dump-teams"), teams).truncate(ui.room()),
        ui.field_value(&lang.get("dump-scoreboard"), &scoreboard),
    ];
    let (lost, extra) = compare(&held, host, uuid);
    let row =
        |color, key: &str, args: Args| ui.text_row(Line::parse_with(&lang.format(key, &args), Style::colored(color)));
    if lost.is_empty() && extra.is_empty() {
        rows.push(row(style::SUCCESS, "dump-same", Args::new()));
    }
    if !lost.is_empty() {
        rows.push(row(style::WARN, "dump-lost", Args::new().arg(list(&lost))));
    }
    if !extra.is_empty() {
        rows.push(row(style::WARN, "dump-extra", Args::new().arg(list(&extra))));
    }
    ui.panel(Line::parse_with(&title, Style::colored(ui.palette.light)), rows, Line::new())
}

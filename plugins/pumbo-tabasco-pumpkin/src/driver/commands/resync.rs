//! `/ui resync <player>`: the client of a player gets everything again, after
//! another plugin reset its scoreboard, for instance.

use std::cell::RefCell;

use pumbo_common::command::Sub;
use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::style;
use pumbo_common::text::Args;

use super::{Run, online};
use crate::driver::host::{Board, Host};
use crate::driver::state::{State, with};
use crate::driver::{apply, players};

pub fn sub() -> Sub<Run> {
    Sub::new("resync", "resync", Run::Resync).usage("<player>", 1).description("resync-description")
}

/// Closes now what the client should not keep; the next runs of the plugin
/// send the rest.
pub fn reply(lang: &Lang, state: &RefCell<State>, host: &mut impl Host, name: &str) -> Text {
    let not_found = || style::error(lang, "command-player-not-found", &Args::new().arg(style::value(name)));
    let Some((uuid, nick)) = online(host, name) else { return not_found() };
    let teams: Vec<String> =
        host.teams(&Board::Player(uuid)).into_iter().filter(|team| team.starts_with("tb_")).collect();
    let calls = with(state, host, |s| {
        let id = s.core.roster().id_of(uuid)?;
        let ops = s.core.resync(id, &teams);
        Some(players::resolve(s.core.roster(), ops))
    });
    let Some(Some(calls)) = calls else { return not_found() };
    apply::run(state, host, calls);
    style::success(lang, "resync-done", &Args::new().arg(style::value(&nick)))
}

#[cfg(test)]
mod tests {
    use pumbo_tabasco_core::api::Text;
    use pumbo_text::NamedColor;

    use super::*;
    use crate::driver::host::{HostBoards, TeamLook};
    use crate::testing::scenario::Stack;

    #[test]
    fn resync_never_creates_an_objective_twice() {
        let mut stack = Stack::new();
        let alfa = stack.host.join("Alfa");
        stack.calm();
        assert_eq!(stack.host.client(alfa).sidebar.as_deref(), Some("tb_sb"));
        // `reset-scoreboard` of another plugin: the server forgets, the client keeps.
        stack.host.foreign_reset(alfa);
        reply(&crate::driver::lang("en"), &stack.state, &mut stack.host, "Alfa");
        stack.calm();
        let client = stack.host.client(alfa);
        assert_eq!(client.broken, Vec::<String>::new());
        assert_eq!(client.sidebar.as_deref(), Some("tb_sb2"));
        assert_eq!(client.team_look("tb_l0").map(|l| l.prefix.plain_text()).as_deref(), Some("Alfa"));
    }

    #[test]
    fn resync_adopts_teams_the_server_has() {
        let mut stack = Stack::new();
        let alfa = stack.host.join("Alfa");
        stack.host.join("Beta");
        stack.calm();
        // A team an earlier run of the plugin left behind.
        let text = |s: &str| Text::new(s).expect("a text");
        let look = TeamLook { prefix: text("old "), suffix: text(""), color: NamedColor::White };
        stack.host.team_create(&Board::Player(alfa), "tb_ngone", &look);
        let warnings = stack.host.host_warnings.len();
        reply(&crate::driver::lang("en"), &stack.state, &mut stack.host, "Alfa");
        stack.calm();
        // Teams the server has are updated, never created a second time.
        assert_eq!(stack.host.host_warnings.get(warnings..), Some(&[][..]), "{:?}", stack.host.host_warnings);
        let client = stack.host.client(alfa);
        assert_eq!(client.broken, Vec::<String>::new());
        assert!(!client.team_names().contains(&"tb_ngone".to_string()), "{:?}", client.team_names());
        assert_eq!(client.team_of("Beta"), Some("tb_nbeta"));
        assert_eq!(client.team_look("tb_nbeta").map(|l| l.prefix.plain_text()).as_deref(), Some("[O] "));
    }

    /// Any number of repairs in a row: the lines of the scoreboard stay.
    #[test]
    fn resync_again_keeps_the_lines() {
        let mut stack = Stack::new();
        let alfa = stack.host.join("Alfa");
        stack.calm();
        let before = stack.host.client(alfa).sidebar_lines();
        assert!(before.as_ref().is_some_and(|(_, lines)| !lines.is_empty()), "{before:?}");
        let warnings = stack.host.host_warnings.len();
        for objective in ["tb_sb2", "tb_sb3", "tb_sb4"] {
            reply(&crate::driver::lang("en"), &stack.state, &mut stack.host, "Alfa");
            stack.calm();
            let client = stack.host.client(alfa);
            assert_eq!(client.broken, Vec::<String>::new());
            assert_eq!(client.sidebar.as_deref(), Some(objective));
            assert_eq!(client.sidebar_lines(), before, "with {objective}");
        }
        assert_eq!(stack.host.host_warnings.get(warnings..), Some(&[][..]), "{:?}", stack.host.host_warnings);
    }
}

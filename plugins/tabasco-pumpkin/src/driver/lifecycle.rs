//! Load and unload with players online. A load takes
//! over the teams the server holds for each player instead of creating them
//! again; an unload takes off what costs one call per player (header,
//! scoreboard, names) and leaves the name tag teams, which would cost a call per pair.

use std::cell::RefCell;
use std::path::Path;

use tabasco_core::api::PlayerEvent;

use super::commands::toggle;
use super::files::{self, SHIPPED};
use super::host::{Board, Host, Level};
use super::own::Own;
use super::state::{State, with};
use super::{apply, players, pump};

/// The start: the state for this Pumpkin, the files, then the players online.
pub fn start(state: &RefCell<State>, host: &mut impl Host, dir: &Path) {
    let version = host.version();
    let loaded_ms = host.now_us() / 1_000;
    let (speed, max_players) = (host.speed(), host.max_players());
    let begin = |s: &mut State| {
        *s = State::new(&version);
        s.own = Own::new(&version, loaded_ms, speed, max_players);
        let mut log = files::prepare_messages(dir);
        log.extend(files::start(dir, SHIPPED, &mut s.core));
        // Registered once (`wit::commands`): a change waits for the next start.
        s.aliases = s.core.settings().commands.registered().0;
        // The choices of players come before anyone joins.
        let (hidden, more) = files::load_hidden(dir, toggle::NAMES);
        for (uuid, kind) in hidden {
            s.core.hide(uuid, kind, true);
        }
        log.extend(more);
        log.extend(s.workarounds.warning(&version).map(|line| (Level::Warn, line)));
        log
    };
    for (level, line) in with(state, host, begin).unwrap_or_default() {
        host.log(level, &line);
    }
    adopt(state, host);
}

/// Players online already (`plugin load` on a running server): each one
/// joins, and the teams of TabascoUI on its scoreboard become teams the
/// mirror knows by name, so the first operation on them is an update.
pub fn adopt(state: &RefCell<State>, host: &mut impl Host) {
    let online: Vec<_> = host
        .players()
        .into_iter()
        .map(|facts| {
            let teams = host.teams(&Board::Player(facts.uuid)).into_iter().filter(|t| t.starts_with("tb_")).collect();
            (facts, teams)
        })
        .collect::<Vec<(_, Vec<String>)>>();
    if online.is_empty() {
        return;
    }
    let now_ms = host.now_us() / 1_000;
    let calls = with(state, host, |s| {
        for (facts, _) in &online {
            s.core.event(PlayerEvent::Join(pump::player(facts)));
        }
        // Takes the joins in; nothing is sent without time.
        s.core.step(now_ms, 0, false);
        let mut ops = Vec::new();
        for (facts, teams) in &online {
            if let Some(id) = s.core.roster().id_of(facts.uuid) {
                ops.extend(s.core.resync(id, teams));
            }
        }
        players::resolve(s.core.roster(), ops)
    });
    if let Some(calls) = calls {
        apply::run(state, host, calls);
    }
}

/// The unload: one round of calls per player.
pub fn stop(state: &RefCell<State>, host: &mut impl Host) {
    let calls = with(state, host, |s| {
        let ops = s.core.unload();
        players::resolve(s.core.roster(), ops)
    });
    if let Some(calls) = calls {
        apply::run(state, host, calls);
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::client_model::Packet;
    use crate::testing::scenario::Stack;

    /// Three players with everything the probe module shows.
    fn three() -> Stack {
        let mut stack = Stack::new();
        for name in ["Alfa", "Beta", "Gamma"] {
            stack.host.join(name);
        }
        stack.calm();
        stack
    }

    #[test]
    fn unload_makes_one_round_of_calls_per_player() {
        let mut stack = three();
        let from = stack.host.sent().len();
        stack.stop();
        let sent = stack.host.sent().get(from..).unwrap_or_default();
        let count = |f: &dyn Fn(&Packet) -> bool| sent.iter().filter(|(_, p)| f(p)).count();
        assert_eq!(count(&|p| matches!(p, Packet::HeaderFooter { .. })), 3);
        assert_eq!(count(&|p| matches!(p, Packet::ObjectiveRemove { .. })), 3);
        // Three lines of the scoreboard of each of three players, no name tag team.
        assert_eq!(count(&|p| matches!(p, Packet::TeamRemove { team } if team.starts_with("tb_l"))), 9);
        assert_eq!(count(&|p| matches!(p, Packet::TeamRemove { .. })), 9, "{sent:?}");
        // Each name goes back to the plain one, for the three players of the world.
        assert_eq!(count(&|p| matches!(p, Packet::InfoName { name: None, .. })), 9);
        assert_eq!(sent.len(), 3 + 3 + 9 + 9, "{sent:?}");
        for (_, client) in stack.host.clients() {
            assert_eq!(client.team_of("Beta"), Some("tb_nbeta"));
            assert_eq!(client.sidebar, None);
        }
    }

    #[test]
    fn load_adopts_teams_the_server_has() {
        let mut stack = three();
        stack.restart();
        stack.calm();
        for (uuid, client) in stack.host.clients() {
            assert_eq!(client.broken, Vec::<String>::new());
            assert_eq!(client.team_look("tb_nbeta").map(|l| l.prefix.plain_text()).as_deref(), Some("[O] "));
            assert_eq!(client.sidebar.as_deref(), Some("tb_sb2"), "a new objective: the old one may be left");
            assert!(client.header.plain_text().starts_with("Online: 3"), "{uuid:?}");
        }
    }

    #[test]
    fn load_never_creates_an_existing_team() {
        let mut stack = three();
        let warnings = stack.host.host_warnings.len();
        stack.restart();
        stack.calm();
        assert_eq!(stack.host.host_warnings.get(warnings..), Some(&[][..]), "{:?}", stack.host.host_warnings);
        let created = stack
            .host
            .sent()
            .iter()
            .filter(|(_, p)| matches!(p, Packet::TeamCreate { team, .. } if team.starts_with("tb_n")));
        assert_eq!(created.count(), 9, "only the first load creates the name tag teams");
    }

    /// A run that ended without its unload leaves the teams of the scoreboard
    /// lines on the server: the next load takes them off before it makes its own.
    #[test]
    fn load_after_a_run_without_unload_keeps_the_lines() {
        use tabasco_core::api::Caps;
        use tabasco_core::engine::Core;

        use crate::driver::state::State;
        use crate::testing::probe_module::Probe;

        let mut stack = three();
        let before: Vec<_> = stack.host.clients().map(|(_, client)| client.sidebar_lines()).collect();
        let warnings = stack.host.host_warnings.len();
        let core = Core::new(Caps::pumpkin(), vec![Box::new(Probe::default())]);
        *stack.state.borrow_mut() = State { core, ..State::default() };
        super::adopt(&stack.state, &mut stack.host);
        stack.calm();
        let after: Vec<_> = stack.host.clients().map(|(_, client)| client.sidebar_lines()).collect();
        assert_eq!(after, before);
        for (_, client) in stack.host.clients() {
            assert_eq!(client.broken, Vec::<String>::new());
            assert_eq!(client.sidebar.as_deref(), Some("tb_sb2"));
        }
        assert_eq!(stack.host.host_warnings.get(warnings..), Some(&[][..]), "{:?}", stack.host.host_warnings);
    }
}

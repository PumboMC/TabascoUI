//! `/pt dump`: what the view sent to a player, next to what the server has on
//! the scoreboard of that player.

use std::collections::BTreeSet;

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::engine::Held;

use super::host::{Board, HostBoards};

/// Teams of PumboTabasco the server lost, with members it lost (`team:
/// member`), and teams only the server has.
pub fn compare(held: &Held, host: &impl HostBoards, player: Uuid) -> (Vec<String>, Vec<String>) {
    let board = Board::Player(player);
    let server: BTreeSet<String> = host.teams(&board).into_iter().filter(|t| t.starts_with("tb_")).collect();
    let lines = held.sidebar.as_ref().map_or(0, |(_, lines)| *lines);
    let sidebar = (0..lines).map(|i| (format!("tb_l{i}"), vec![format!("§{i:x}")]));
    let wanted: Vec<(String, Vec<String>)> = held.teams.iter().cloned().chain(sidebar).collect();
    let mut lost = Vec::new();
    for (team, members) in &wanted {
        if !server.contains(team) {
            lost.push(team.clone());
            continue;
        }
        let there = host.team_members(&board, team);
        lost.extend(members.iter().filter(|m| !there.contains(m)).map(|m| format!("{team}: {m}")));
    }
    let extra = server.into_iter().filter(|t| !wanted.iter().any(|(w, _)| w == t)).collect();
    (lost, extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::commands::dump::reply;
    use crate::driver::host::HostBoards;
    use crate::testing::scenario::Stack;

    #[test]
    fn dump_names_a_team_the_server_lost() {
        let mut stack = Stack::new();
        let alfa = stack.host.join("Alfa");
        stack.host.join("Beta");
        stack.calm();
        let held = {
            let s = stack.state.borrow();
            let id = s.core.roster().id_of(alfa).expect("online");
            s.core.dump(id).expect("a client")
        };
        assert_eq!(compare(&held, &stack.host, alfa), (vec![], vec![]));
        // Another plugin takes a team of PumboTabasco off the scoreboard of Alfa.
        stack.host.team_remove(&Board::Player(alfa), "tb_nbeta");
        assert_eq!(compare(&held, &stack.host, alfa), (vec!["tb_nbeta".to_string()], vec![]));
        let text = reply(&crate::driver::lang("en"), &stack.state, &mut stack.host, "alfa").plain();
        assert!(text.contains("tb_nbeta"), "{text}");
    }
}

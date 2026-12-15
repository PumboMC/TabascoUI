//! Teams, objectives and scores of the fake host, as Pumpkin 0.3.0 keeps
//! them: `update-team` forgets the members and sends only the parameters,
//! adding a member takes it out of the team the host has it in first (that
//! same team too) with a packet of its own, creating what exists is a warning
//! in the server log (`world/scoreboard.rs`).

use std::collections::BTreeMap;

use pumbo_common::id::Uuid;
use pumbo_text::Component;
use tabasco_core::api::Text;

use super::client_model::{Look, Packet};
use super::fake_host::FakeHost;
use crate::driver::host::{Board, HostBoards, TeamLook};

/// One scoreboard of the host.
#[derive(Debug, Default)]
pub struct FakeBoard {
    teams: BTreeMap<String, (Look, Vec<String>)>,
    objectives: BTreeMap<String, Component>,
    sidebar: Option<String>,
    scores: BTreeMap<(String, String), i32>,
}

fn look(team: &str, look: &TeamLook) -> Look {
    Look {
        prefix: look.prefix.component().clone(),
        suffix: look.suffix.component().clone(),
        display_name: Component::text(team),
    }
}

impl FakeHost {
    fn board(&mut self, board: &Board) -> &mut FakeBoard {
        self.boards.entry(board.clone()).or_default()
    }

    /// What `Scoreboard::send_to_player` sends to a player who joins.
    pub(super) fn send_board(&mut self, to: Uuid, board: &Board) {
        let Some(b) = self.boards.get(board) else { return };
        let mut packets: Vec<Packet> = b
            .objectives
            .iter()
            .map(|(objective, title)| Packet::ObjectiveCreate { objective: objective.clone(), title: title.clone() })
            .collect();
        packets.extend(b.sidebar.iter().map(|o| Packet::DisplaySidebar { objective: Some(o.clone()) }));
        packets.extend(b.scores.iter().map(|((entry, objective), value)| Packet::ScoreSet {
            entry: entry.clone(),
            objective: objective.clone(),
            value: *value,
        }));
        packets.extend(b.teams.iter().map(|(team, (look, members))| Packet::TeamCreate {
            team: team.clone(),
            look: look.clone(),
            members: members.clone(),
        }));
        for packet in packets {
            self.send(to, packet);
        }
    }

    /// `/team leave` of an admin or another plugin.
    pub fn foreign_team_leave(&mut self, board: &Board, team: &str, entry: &str) {
        let Some((_, members)) = self.board(board).teams.get_mut(team) else { return };
        if !members.iter().any(|m| m == entry) {
            return;
        }
        members.retain(|m| m != entry);
        self.broadcast(board, &Packet::TeamLeave { team: team.into(), members: vec![entry.into()] });
    }

    /// `reset-scoreboard` of another plugin: the server forgets the scoreboard
    /// of a player and tells its client nothing.
    pub fn foreign_reset(&mut self, player: Uuid) {
        self.boards.remove(&Board::Player(player));
    }

    fn warn(&mut self, line: String) {
        self.host_warnings.push(line);
    }
}

impl HostBoards for FakeHost {
    fn team_create(&mut self, board: &Board, team: &str, team_look: &TeamLook) {
        if self.board(board).teams.contains_key(team) {
            return self.warn(format!("Tried to create Team which already exists, {team}"));
        }
        let look = look(team, team_look);
        self.board(board).teams.insert(team.into(), (look.clone(), Vec::new()));
        self.broadcast(board, &Packet::TeamCreate { team: team.into(), look, members: Vec::new() });
    }

    fn team_update(&mut self, board: &Board, team: &str, team_look: &TeamLook) {
        let look = look(team, team_look);
        let Some(known) = self.board(board).teams.get_mut(team) else {
            return self.warn(format!("Tried to update Team which does not exist, {team}"));
        };
        // The bug: the new team replaces the old one, members and all.
        *known = (look.clone(), Vec::new());
        self.broadcast(board, &Packet::TeamUpdate { team: team.into(), look });
    }

    fn team_add(&mut self, board: &Board, team: &str, entry: &str) {
        if !self.board(board).teams.contains_key(team) {
            return self.warn(format!("Tried to add player to Team which does not exist, {team}"));
        }
        // Pumpkin 0.3.0 (0.2.x sent nothing for a member it had in that team
        // and left a member of another team in both).
        if let Some(previous) = self.team_of(board, entry) {
            if let Some((_, members)) = self.board(board).teams.get_mut(&previous) {
                members.retain(|m| m != entry);
            }
            self.broadcast(board, &Packet::TeamLeave { team: previous, members: vec![entry.into()] });
        }
        if let Some((_, members)) = self.board(board).teams.get_mut(team) {
            members.push(entry.into());
        }
        self.broadcast(board, &Packet::TeamJoin { team: team.into(), members: vec![entry.into()] });
    }

    fn team_forget(&mut self, board: &Board, team: &str) {
        let Some((look, members)) = self.board(board).teams.get_mut(team) else {
            return self.warn(format!("Tried to update Team which does not exist, {team}"));
        };
        members.clear();
        let look = look.clone();
        self.broadcast(board, &Packet::TeamUpdate { team: team.into(), look });
    }

    fn team_remove(&mut self, board: &Board, team: &str) {
        if self.board(board).teams.remove(team).is_none() {
            return self.warn(format!("Tried to remove Team which does not exist, {team}"));
        }
        self.broadcast(board, &Packet::TeamRemove { team: team.into() });
    }

    fn team_of(&self, board: &Board, entry: &str) -> Option<String> {
        let b = self.boards.get(board)?;
        b.teams.iter().find(|(_, (_, members))| members.iter().any(|m| m == entry)).map(|(team, _)| team.clone())
    }

    fn teams(&self, board: &Board) -> Vec<String> {
        self.boards.get(board).map(|b| b.teams.keys().cloned().collect()).unwrap_or_default()
    }

    /// The three worlds of a Pumpkin server.
    fn worlds(&self) -> Vec<String> {
        ["minecraft:overworld", "minecraft:the_nether", "minecraft:the_end"].map(String::from).to_vec()
    }

    fn team_members(&self, board: &Board, team: &str) -> Vec<String> {
        self.boards.get(board).and_then(|b| b.teams.get(team)).map(|(_, m)| m.clone()).unwrap_or_default()
    }

    fn objective_add(&mut self, board: &Board, objective: &str, title: &Text) {
        if self.board(board).objectives.contains_key(objective) {
            return self.warn(format!("Tried to create an objective which already exists: {objective}"));
        }
        let title = title.component().clone();
        self.board(board).objectives.insert(objective.into(), title.clone());
        self.broadcast(board, &Packet::ObjectiveCreate { objective: objective.into(), title });
    }

    fn objective_title(&mut self, board: &Board, objective: &str, title: &Text) {
        let title = title.component().clone();
        let Some(known) = self.board(board).objectives.get_mut(objective) else {
            return self.warn(format!("Tried to update an objective which does not exist: {objective}"));
        };
        *known = title.clone();
        self.broadcast(board, &Packet::ObjectiveUpdate { objective: objective.into(), title });
    }

    fn objective_remove(&mut self, board: &Board, objective: &str) {
        let b = self.board(board);
        if b.objectives.remove(objective).is_none() {
            return self.warn(format!("Tried to remove an objective which does not exist: {objective}"));
        }
        b.scores.retain(|(_, o), _| o != objective);
        if b.sidebar.as_deref() == Some(objective) {
            b.sidebar = None;
        }
        self.broadcast(board, &Packet::ObjectiveRemove { objective: objective.into() });
    }

    fn sidebar_show(&mut self, board: &Board, objective: &str) {
        self.board(board).sidebar = Some(objective.into());
        self.broadcast(board, &Packet::DisplaySidebar { objective: Some(objective.into()) });
    }

    fn score_set(&mut self, board: &Board, entry: &str, objective: &str, value: i32) {
        let b = self.board(board);
        if !b.objectives.contains_key(objective) {
            return self.warn(format!("Tried to place a score into an objective which does not exist: {objective}"));
        }
        b.scores.insert((entry.into(), objective.into()), value);
        self.broadcast(board, &Packet::ScoreSet { entry: entry.into(), objective: objective.into(), value });
    }

    fn score_remove(&mut self, board: &Board, entry: &str, objective: &str) {
        self.board(board).scores.remove(&(entry.into(), objective.into()));
        self.broadcast(board, &Packet::ScoreReset { entry: entry.into(), objective: objective.into() });
    }
}

#[cfg(test)]
mod tests {
    use pumbo_text::NamedColor;
    use tabasco_core::api::Text;

    use super::*;
    use crate::driver::host::{Board, HostBoards, TeamLook};
    use crate::testing::client_model::Packet;

    const OVERWORLD: &str = "minecraft:overworld";
    const NETHER: &str = "minecraft:the_nether";

    fn look(prefix: &str) -> TeamLook {
        let text = Text::new(prefix).expect("a text");
        TeamLook { prefix: text, suffix: Text::new("").expect("a text"), color: NamedColor::White }
    }

    fn world() -> Board {
        Board::World(OVERWORLD.into())
    }

    #[test]
    fn update_team_forgets_members_and_sends_only_parameters() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let board = Board::Player(alfa);
        host.team_create(&board, "tb_l0", &look("a"));
        host.team_add(&board, "tb_l0", "§0");
        host.team_update(&board, "tb_l0", &look("b"));
        assert_eq!(host.team_members(&board, "tb_l0"), Vec::<String>::new());
        assert!(matches!(host.packets_to(alfa).last(), Some(Packet::TeamUpdate { team, .. }) if team == "tb_l0"));
        // The client keeps the member; the host has forgotten it.
        assert_eq!(host.client(alfa).members("tb_l0"), ["§0"]);
    }

    #[test]
    fn adding_a_member_takes_him_out_of_his_team_first() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let board = Board::Player(alfa);
        host.team_create(&board, "a", &look("a"));
        host.team_create(&board, "b", &look("b"));
        host.team_add(&board, "a", "Beta");
        let before = host.packets_to(alfa).len();
        // The same team too: a leave, then a join.
        host.team_add(&board, "a", "Beta");
        let sent: Vec<&Packet> = host.packets_to(alfa).into_iter().skip(before).collect();
        assert!(matches!(sent.as_slice(), [Packet::TeamLeave { .. }, Packet::TeamJoin { .. }]), "{sent:?}");
        host.team_add(&board, "b", "Beta");
        assert_eq!(host.team_members(&board, "a"), Vec::<String>::new());
        assert_eq!(host.client(alfa).team_of("Beta"), Some("b"));
        assert!(host.client(alfa).broken.is_empty());
    }

    #[test]
    fn forgetting_keeps_the_look_and_the_client_keeps_the_members() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let board = Board::Player(alfa);
        host.team_create(&board, "tb_l0", &look("a"));
        host.team_add(&board, "tb_l0", "§0");
        host.team_forget(&board, "tb_l0");
        assert_eq!(host.team_members(&board, "tb_l0"), Vec::<String>::new());
        assert_eq!(host.client(alfa).members("tb_l0"), ["§0"]);
        let last = host.packets_to(alfa).last().cloned();
        assert!(matches!(last, Some(Packet::TeamUpdate { look, .. }) if look.prefix.plain_text() == "a"), "{last:?}");
    }

    #[test]
    fn player_board_is_empty_after_a_rejoin() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        host.team_create(&Board::Player(alfa), "tb_l0", &look("a"));
        host.objective_add(&Board::Player(alfa), "tb_sb", &look("t").prefix);
        host.leave(alfa);
        let again = host.join("Alfa");
        assert_eq!(again, alfa);
        assert_eq!(host.teams(&Board::Player(alfa)), Vec::<String>::new());
        assert!(host.client(alfa).team_names().is_empty());
        assert!(host.client(alfa).objectives.is_empty());
    }

    #[test]
    fn existing_objective_is_only_a_warning() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let board = Board::Player(alfa);
        let title = look("t").prefix;
        host.objective_add(&board, "tb_sb", &title);
        host.objective_add(&board, "tb_sb", &title);
        host.objective_remove(&board, "nope");
        let creates = host.packets_to(alfa).iter().filter(|p| matches!(p, Packet::ObjectiveCreate { .. })).count();
        assert_eq!(creates, 1);
        assert_eq!(host.host_warnings.len(), 2);
        assert!(host.client(alfa).broken.is_empty());
    }

    #[test]
    fn existing_team_is_only_a_warning() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        host.team_create(&world(), "tb_nalfa", &look("a"));
        host.team_create(&world(), "tb_nalfa", &look("b"));
        let creates = host.packets_to(alfa).iter().filter(|p| matches!(p, Packet::TeamCreate { .. })).count();
        assert_eq!(creates, 1);
        assert_eq!(host.host_warnings.len(), 1);
    }

    #[test]
    fn world_board_reaches_only_players_of_that_world() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let gamma = host.join("Gamma");
        host.change_world(gamma, NETHER);
        host.team_create(&world(), "tb_nalfa", &look("a"));
        host.team_add(&world(), "tb_nalfa", "Alfa");
        assert_eq!(host.client(alfa).members("tb_nalfa"), ["Alfa"]);
        assert!(host.client(gamma).team_names().is_empty());
        // The server sends the board of the world to a player who joins it.
        let beta = host.join("Beta");
        assert_eq!(host.client(beta).members("tb_nalfa"), ["Alfa"]);
    }

    #[test]
    fn traveller_gets_no_teams_of_the_new_world() {
        let mut host = FakeHost::new();
        let gamma = host.join("Gamma");
        host.change_world(gamma, NETHER);
        host.team_create(&world(), "tb_nalfa", &look("a"));
        host.change_world(gamma, OVERWORLD);
        assert!(host.client(gamma).team_names().is_empty());
        host.team_update(&world(), "tb_nalfa", &look("b"));
        assert!(host.client(gamma).team_names().is_empty());
        assert!(host.client(gamma).broken.is_empty());
    }

    #[test]
    fn foreign_leave_breaks_a_viewer_who_holds_the_member_elsewhere() {
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let beta = host.join("Beta");
        host.team_create(&world(), "tb_nalfa", &look("a"));
        host.team_add(&world(), "tb_nalfa", "Alfa");
        host.team_create(&Board::Player(beta), "tb_valfa", &look("v"));
        host.team_add(&Board::Player(beta), "tb_valfa", "Alfa");
        host.foreign_team_leave(&world(), "tb_nalfa", "Alfa");
        assert!(host.client(alfa).broken.is_empty());
        assert_eq!(host.client(beta).broken.len(), 1);
    }
}

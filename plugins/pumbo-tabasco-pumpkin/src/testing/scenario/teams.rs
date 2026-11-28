//! An actor for admins and other plugins: a team of their own on the board of
//! a world (`/team` in the console) or on the board of a player (another
//! plugin), whose members join and leave while players play.

use pumbo_tabasco_core::api::Text;
use pumbo_text::NamedColor;

use super::Stack;
use super::players::NICKS;
use crate::driver::host::{Board, HostBoards, TeamLook};
use crate::testing::FakeHost;
use crate::testing::probe_module::NETHER;

/// The team of the console or of the other plugin, on every board.
const TEAM: &str = "red";

/// Whose board the team is on.
#[derive(Debug, Clone, Copy)]
pub enum Owner {
    /// The console: the board of the overworld, or (`true`) of the nether.
    World(bool),
    /// Another plugin: the board of the player of this nick.
    Player(usize),
}

/// What happens to the team; the numbers pick nicks.
#[derive(Debug, Clone, Copy)]
pub enum TeamAct {
    /// `team add` when the team is missing, then `team join`.
    Join(usize),
    /// `team leave`.
    Leave(usize),
    /// `team empty`: every member leaves.
    Empty,
    /// `team remove`.
    Remove,
}

fn nick(i: usize) -> &'static str {
    NICKS.get(i).copied().unwrap_or("Alfa")
}

impl Stack {
    pub fn team(&mut self, owner: Owner, act: TeamAct) {
        let Some(board) = self.board_of(owner) else { return };
        match act {
            TeamAct::Join(i) => self.join_team(&board, nick(i)),
            TeamAct::Leave(i) => self.leave_team(&board, nick(i)),
            TeamAct::Empty => {
                for member in self.host.team_members(&board, TEAM) {
                    self.host.foreign_team_leave(&board, TEAM, &member);
                }
            }
            TeamAct::Remove => {
                if self.host.teams(&board).iter().any(|team| team == TEAM) {
                    self.host.team_remove(&board, TEAM);
                }
            }
        }
    }

    /// The board of `owner`; none for a player who is not online.
    pub(super) fn board_of(&self, owner: Owner) -> Option<Board> {
        match owner {
            Owner::World(nether) => Some(Board::World(if nether { NETHER } else { "minecraft:overworld" }.into())),
            Owner::Player(i) => {
                let uuid = FakeHost::uuid_of(nick(i));
                self.host.player(uuid).map(|_| Board::Player(uuid))
            }
        }
    }

    /// `team add` when the team is missing, then `team join` of `entry`.
    pub(super) fn join_team(&mut self, board: &Board, entry: &str) {
        if !self.host.teams(board).iter().any(|team| team == TEAM) {
            let Ok(empty) = Text::new("") else { return };
            let look = TeamLook { prefix: empty.clone(), suffix: empty, color: NamedColor::White };
            self.host.team_create(board, TEAM, &look);
        }
        self.host.team_add(board, TEAM, entry);
    }

    /// `team leave` of `entry`.
    pub(super) fn leave_team(&mut self, board: &Board, entry: &str) {
        self.host.foreign_team_leave(board, TEAM, entry);
    }
}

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
        let board = match owner {
            Owner::World(nether) => Board::World(if nether { NETHER } else { "minecraft:overworld" }.into()),
            Owner::Player(i) => {
                let uuid = FakeHost::uuid_of(nick(i));
                if self.host.player(uuid).is_none() {
                    return;
                }
                Board::Player(uuid)
            }
        };
        let exists = self.host.teams(&board).iter().any(|team| team == TEAM);
        match act {
            TeamAct::Join(i) => {
                if !exists {
                    let Ok(empty) = Text::new("") else { return };
                    let look = TeamLook { prefix: empty.clone(), suffix: empty, color: NamedColor::White };
                    self.host.team_create(&board, TEAM, &look);
                }
                self.host.team_add(&board, TEAM, nick(i));
            }
            TeamAct::Leave(i) => self.host.foreign_team_leave(&board, TEAM, nick(i)),
            TeamAct::Empty => {
                for member in self.host.team_members(&board, TEAM) {
                    self.host.foreign_team_leave(&board, TEAM, &member);
                }
            }
            TeamAct::Remove if exists => self.host.team_remove(&board, TEAM),
            TeamAct::Remove => {}
        }
    }
}

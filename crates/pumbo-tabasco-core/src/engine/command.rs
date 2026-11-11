//! Commands the core answers: what the client of a player holds, and a repair
//! after the server and that client went apart from the mirror.

use super::Core;
use crate::api::PlayerId;
use crate::view::Op;

/// What the view sent to the client of a player.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Held {
    /// Name tag teams on its scoreboard, with their members.
    pub teams: Vec<(String, Vec<String>)>,
    /// The sidebar objective and its number of lines.
    pub sidebar: Option<(String, usize)>,
    pub bars: usize,
}

impl Core {
    pub fn dump(&self, player: PlayerId) -> Option<Held> {
        let client = self.view.clients.get(&player)?;
        let sidebar = client.mirror.sidebar.as_ref().map(|s| (s.objective.clone(), s.lines.len()));
        Some(Held { teams: client.teams.list(), sidebar, bars: client.mirror.bars.len() })
    }

    /// `teams` (`tb_*`) are on the scoreboard of `player` on the server. What
    /// the mirror says is open is closed now, by the operations that come
    /// back; then the client gets everything again.
    pub fn resync(&mut self, player: PlayerId, teams: &[String]) -> Vec<Op> {
        self.view.desync(&self.roster, player, teams)
    }
}

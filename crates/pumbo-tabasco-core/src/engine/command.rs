//! Commands the core answers: what the client of a player holds, and a repair
//! after the server and that client went apart from the mirror.

use super::Core;
use crate::api::PlayerId;
use crate::view::mirror::line;
use crate::view::{Op, diff};

/// What the view sent to the client of a player.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Held {
    /// Name tag teams on its scoreboard, with their members.
    pub teams: Vec<(String, Vec<String>)>,
    /// The scoreboard objective and its number of lines.
    pub scoreboard: Option<(String, usize)>,
    /// The team of each scoreboard line, with its entry unless it was left out.
    pub lines: Vec<(String, Vec<String>)>,
}

impl Core {
    pub fn dump(&self, player: PlayerId) -> Option<Held> {
        let client = self.view.clients.get(&player)?;
        let scoreboard = client.mirror.scoreboard.as_ref().map(|s| (s.objective.clone(), s.lines.len()));
        let mut lines = Vec::new();
        if let Some(open) = &client.mirror.scoreboard {
            for n in (0..open.lines.len()).map(|i| u8::try_from(i).unwrap_or(u8::MAX)) {
                let (team, entry) = line(n);
                lines.push((team, if open.skipped.contains(&n) { Vec::new() } else { vec![entry] }));
            }
        }
        Some(Held { teams: client.teams.list(), scoreboard, lines })
    }

    /// The driver left `member` out of `team` on the scoreboard of `viewer`:
    /// a team of another plugin or of an admin holds him (`ARCHITEKTURA` §5.4).
    pub fn skip(&mut self, viewer: PlayerId, team: &str, member: &str) {
        self.view.skip(viewer, team, member);
    }

    /// Members left out: the scoreboard, the team they belong to, the member.
    pub fn skipped(&self) -> Vec<(PlayerId, String, String)> {
        self.view.skipped()
    }

    /// The driver added `member`, left out before, to `team` on the scoreboard of `viewer`.
    pub fn rejoin(&mut self, viewer: PlayerId, team: &str, member: &str) {
        self.view.rejoin(viewer, team, member);
    }

    /// `teams` (`tb_*`) are on the scoreboard of `player` on the server. What
    /// the mirror says is open is closed now, by the operations that come
    /// back; then the client gets everything again.
    pub fn resync(&mut self, player: PlayerId, teams: &[String]) -> Vec<Op> {
        self.view.desync(&self.roster, player, teams)
    }

    /// What the plugin takes off every client when it unloads: header,
    /// scoreboard and names it set, one round per player. Name tag teams stay
    /// until the player leaves or the plugin loads again and adopts them.
    pub fn unload(&mut self) -> Vec<Op> {
        let mut out = Vec::new();
        for (id, client) in &mut self.view.clients {
            diff::header(*id, None, &mut client.mirror, &mut out);
            diff::scoreboard(*id, None, &mut client.mirror, &mut out);
            diff::tab_name(*id, None, &mut client.mirror, &mut out);
        }
        out
    }
}

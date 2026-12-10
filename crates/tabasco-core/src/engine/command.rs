//! Commands the core answers: what the client of a player holds, and a repair
//! after the server and that client went apart from the mirror.

use pumbo_common::id::Uuid;

use super::Core;
use crate::api::{Kind, PlayerId};
use crate::view::audience::{FIRST, Item, TAGS};
use crate::view::mirror::line;
use crate::view::{Op, diff};

/// What waits in one class of the view (`/ui cpu`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backlog {
    pub class: u8,
    pub count: usize,
    /// The object that waits longest, and for how many milliseconds.
    pub oldest: Option<(Item, u64)>,
}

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
        Some(Held { teams: client.teams.list(&self.view.records), scoreboard, lines })
    }

    /// The name of name tag team `team` (`Item::Team`).
    pub fn team(&self, team: u32) -> Option<&str> {
        self.view.records.get(team).map(|r| r.name.as_str())
    }

    /// The objects that wait to be sent, class by class from the first
    /// images (`ARCHITEKTURA` §3.7), at `now_ms`.
    pub fn backlog(&self, now_ms: u64) -> Vec<Backlog> {
        (FIRST..=TAGS)
            .map(|class| {
                let queue = self.view.queued(class);
                let oldest = queue.and_then(|q| q.first_key_value()).map(|(_, item)| item);
                let age = |item: &Item| self.view.marks.get(item).map(|mark| now_ms.saturating_sub(mark.at_ms));
                Backlog {
                    class,
                    count: queue.map_or(0, |q| q.len()),
                    oldest: oldest.and_then(|item| Some((item.clone(), age(item)?))),
                }
            })
            .collect()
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

    /// The player of `uuid`, online or not, hides (`true`) things of `kind`
    /// or shows them again (`/ui toggle`); the choice is kept by UUID. `false`
    /// when it was so already. For a player online the change goes out with
    /// the next step: his renders of the modules of that kind and the values
    /// they ask go, or come back.
    pub fn hide(&mut self, uuid: Uuid, kind: Kind, hidden: bool) -> bool {
        if !self.roster.hide(uuid, kind, hidden) {
            return false;
        }
        if let Some(id) = self.roster.id_of(uuid) {
            self.toggled(id, kind, hidden);
            self.view.again(id, kind);
        }
        true
    }

    /// Every choice to hide, for the file that keeps them.
    pub fn hidden(&self) -> Vec<(Uuid, Kind)> {
        self.roster.hidden().collect()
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

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;

    use crate::api::config::Candidate;
    use crate::api::{Caps, Edition, GameMode, Kind, Player, PlayerEvent, ValueReply};
    use crate::engine::Core;
    use crate::modules::scoreboard::Scoreboard;
    use crate::view::Op;

    fn join(core: &mut Core, name: &str, uuid: u128) {
        core.event(PlayerEvent::Join(Player {
            uuid: Uuid(uuid),
            name: name.into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        }));
    }

    /// The players asked about at `now_ms`, each answered with `1`; then
    /// every operation, as `nick op`.
    fn run(core: &mut Core, now_ms: u64) -> (Vec<String>, Vec<String>) {
        core.step(now_ms, 0, true);
        let nick = |core: &Core, id| core.roster().get(id).map_or("all".to_string(), |p| p.name.clone());
        let mut asked = Vec::new();
        while let Some((ticket, requests)) = core.fetch(now_ms, u32::MAX, true) {
            asked.extend(requests.iter().map(|r| r.player.map_or("all".into(), |p| nick(core, p))));
            core.values(ticket, vec![ValueReply::Value("1".into()); requests.len()], 0);
        }
        let mut ops = Vec::new();
        loop {
            let portion = core.serve(u32::MAX);
            if portion.is_empty() {
                break;
            }
            ops.extend(portion.into_iter().filter_map(|op| match op {
                Op::ScoreboardOpen { viewer, .. } => Some(format!("{} open", nick(core, viewer))),
                Op::ScoreboardClose { viewer, .. } => Some(format!("{} close", nick(core, viewer))),
                _ => None,
            }));
        }
        asked.sort();
        (asked, ops)
    }

    #[test]
    fn hidden_scoreboard_asks_no_values() {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Scoreboard::default())]);
        let file = "[[boards]]\ntitle = \"Top\"\nlines = [\"Rank %x_rank%\"]\n";
        core.commit(Candidate::from_texts([("scoreboard.toml".to_string(), file.to_string())])).expect("a good file");
        // Alfa hid it in an earlier session: the choice is there before he joins.
        assert!(core.hide(Uuid(1), Kind::Scoreboard, true));
        join(&mut core, "Alfa", 1);
        join(&mut core, "Beta", 2);
        assert_eq!(run(&mut core, 0), (vec!["Beta".to_string()], vec!["Beta open".to_string()]));
        // Beta hides it: it closes, and nobody is asked any more.
        assert!(core.hide(Uuid(2), Kind::Scoreboard, true));
        assert!(!core.hide(Uuid(2), Kind::Scoreboard, true), "hidden already");
        assert_eq!(run(&mut core, 1_000), (vec![], vec!["Beta close".to_string()]));
        assert_eq!(run(&mut core, 5_000), (vec![], vec![]));
        // Alfa shows it again: his values are asked and it opens.
        assert!(core.hide(Uuid(1), Kind::Scoreboard, false));
        assert_eq!(run(&mut core, 6_000), (vec!["Alfa".to_string()], vec!["Alfa open".to_string()]));
        assert_eq!(core.hidden(), [(Uuid(2), Kind::Scoreboard)]);
    }
}

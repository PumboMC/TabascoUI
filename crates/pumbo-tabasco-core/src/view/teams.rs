//! Name tag teams. A client drops the connection when it is told to take a
//! member out of a team the member is not in (T2), so the view never says
//! that: a player is the one member of his own team, and a team that nobody
//! wants goes whole. Every team has one record for all clients (its name, its
//! player and his nick); a client keeps only the digest of the look it got.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};

use super::op::Op;
use crate::api::{PlayerId, Tag};

/// A client does not hold the team.
const NONE: u64 = 0;
/// A team found on the server, whose texts the view does not know.
const UNKNOWN: u64 = 1;

/// The digest of what a team shows: its texts, its color and its member.
fn digest(tag: &Tag, nick: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    (tag.prefix.digest(), tag.suffix.digest(), tag.color, nick).hash(&mut hasher);
    hasher.finish().max(UNKNOWN + 1)
}

/// What one client holds: by team number, the digest of what it got.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Teams {
    held: Vec<u64>,
    /// Teams whose member the driver left where he is: in a team of another
    /// plugin or of an admin.
    skipped: BTreeSet<u32>,
}

impl Teams {
    fn get(&self, team: u32) -> u64 {
        self.held.get(team as usize).copied().unwrap_or(NONE)
    }

    fn set(&mut self, team: u32, digest: u64) {
        let at = team as usize;
        if self.held.len() <= at {
            self.held.resize(at + 1, NONE);
        }
        if let Some(slot) = self.held.get_mut(at) {
            *slot = digest;
        }
    }

    /// Brings team `team` to `wanted` (`None`: no such team). The first
    /// operation on a team creates it, later ones update it.
    pub fn diff(
        &mut self,
        viewer: PlayerId,
        team: u32,
        records: &mut TeamRecords,
        wanted: Option<&Tag>,
        out: &mut Vec<Op>,
    ) {
        let had = self.get(team);
        let Some(record) = records.get(team) else { return };
        let Some(tag) = wanted else {
            if had != NONE {
                out.push(Op::TeamDrop { viewer, team: record.name.clone() });
                self.set(team, NONE);
                self.skipped.remove(&team);
                records.let_go(team);
            }
            return;
        };
        let now = digest(tag, &record.nick);
        if had == now {
            return;
        }
        let (name, members) = (record.name.clone(), vec![record.nick.clone()]);
        if had == NONE {
            out.push(Op::TeamCreate { viewer, team: name, tag: tag.clone(), members });
            records.hold(team);
        } else {
            out.push(Op::TeamUpdate { viewer, team: name, tag: tag.clone(), members });
        }
        self.set(team, now);
        // Asked for again here; the driver says when it skips it again.
        self.skipped.remove(&team);
    }

    /// A team the server has, with texts the view does not know: the first
    /// operation on it is an update. Gives its number.
    pub fn adopt(&mut self, records: &mut TeamRecords, name: &str) -> u32 {
        let team = records.adopt(name);
        if self.get(team) == NONE {
            records.hold(team);
        }
        self.set(team, UNKNOWN);
        team
    }

    /// The client is gone or starts again: it holds no team any more.
    pub fn let_go(&self, records: &mut TeamRecords) {
        for team in self.numbers() {
            records.let_go(team);
        }
    }

    /// The driver left the member of `team` out of it.
    pub fn skip(&mut self, team: u32) {
        if self.holds(team) {
            self.skipped.insert(team);
        }
    }

    /// The driver added the member of `team`, left out before, to it.
    pub fn rejoin(&mut self, team: u32) {
        self.skipped.remove(&team);
    }

    pub fn holds(&self, team: u32) -> bool {
        self.get(team) != NONE
    }

    /// The numbers of the teams held.
    pub fn numbers(&self) -> Vec<u32> {
        let held = self.held.iter().enumerate().filter(|(_, digest)| **digest != NONE);
        held.filter_map(|(team, _)| u32::try_from(team).ok()).collect()
    }

    /// The teams held, by name, with their member unless he was left out or
    /// the view does not know it.
    pub fn list(&self, records: &TeamRecords) -> Vec<(String, Vec<String>)> {
        let mut out: Vec<(String, Vec<String>)> = self
            .numbers()
            .into_iter()
            .filter_map(|team| {
                let record = records.get(team)?;
                let known = self.get(team) != UNKNOWN && !self.skipped.contains(&team);
                Some((record.name.clone(), if known { vec![record.nick.clone()] } else { Vec::new() }))
            })
            .collect();
        out.sort();
        out
    }

    /// Every member left out, with his team.
    pub fn left_out<'a>(&'a self, records: &'a TeamRecords) -> impl Iterator<Item = (&'a str, &'a str)> {
        self.skipped.iter().filter_map(|team| records.get(*team).map(|r| (r.name.as_str(), r.nick.as_str())))
    }
}

/// One record of a team for every client.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub name: String,
    /// The player of the team; `None` after he left, while clients still
    /// hold it, and for a team found on the server.
    pub owner: Option<PlayerId>,
    /// His nick, the one member.
    pub nick: String,
    /// Clients that hold the team.
    holders: u32,
}

/// The name tag teams of the view, by number. Names are `tb_n` and the nick
/// in lower case, the same for every viewer and again when the player comes
/// back; nicks that differ only by case get `_2`, `_3`, … in the order they
/// came. A number is used again once no client holds its team and it has no
/// player.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TeamRecords {
    records: Vec<Option<Record>>,
    free: Vec<u32>,
    by_name: BTreeMap<String, u32>,
    by_owner: BTreeMap<PlayerId, u32>,
}

impl TeamRecords {
    pub fn get(&self, team: u32) -> Option<&Record> {
        self.records.get(team as usize)?.as_ref()
    }

    fn get_mut(&mut self, team: u32) -> Option<&mut Record> {
        self.records.get_mut(team as usize)?.as_mut()
    }

    /// The number of a team, by its name.
    pub fn number(&self, name: &str) -> Option<u32> {
        self.by_name.get(name).copied()
    }

    /// The team of `player`, named after `nick` when he has none yet.
    pub fn of(&mut self, player: PlayerId, nick: &str) -> u32 {
        if let Some(team) = self.by_owner.get(&player) {
            return *team;
        }
        let base = format!("tb_n{}", nick.to_lowercase());
        let mut name = base.clone();
        for n in 2_u32.. {
            let taken = self.number(&name).and_then(|team| self.get(team)).is_some_and(|r| r.owner.is_some());
            if !taken {
                break;
            }
            name = format!("{base}_{n}");
        }
        let team = self.adopt(&name);
        if let Some(record) = self.get_mut(team) {
            record.owner = Some(player);
            record.nick = nick.into();
        }
        self.by_owner.insert(player, team);
        team
    }

    /// The player left: his team has no player any more. Gives its number.
    pub fn free(&mut self, player: PlayerId) -> Option<u32> {
        let team = self.by_owner.remove(&player)?;
        if let Some(record) = self.get_mut(team) {
            record.owner = None;
        }
        self.release(team);
        Some(team)
    }

    /// The number of the team named `name`, a new one for a name the view does not know.
    fn adopt(&mut self, name: &str) -> u32 {
        if let Some(team) = self.number(name) {
            return team;
        }
        let record = Record { name: name.into(), owner: None, nick: String::new(), holders: 0 };
        let team = match self.free.pop() {
            Some(team) => {
                if let Some(slot) = self.records.get_mut(team as usize) {
                    *slot = Some(record);
                }
                team
            }
            None => {
                self.records.push(Some(record));
                u32::try_from(self.records.len() - 1).unwrap_or(u32::MAX)
            }
        };
        self.by_name.insert(name.into(), team);
        team
    }

    fn hold(&mut self, team: u32) {
        if let Some(record) = self.get_mut(team) {
            record.holders += 1;
        }
    }

    fn let_go(&mut self, team: u32) {
        if let Some(record) = self.get_mut(team) {
            record.holders = record.holders.saturating_sub(1);
        }
        self.release(team);
    }

    /// A team without a player that no client holds goes, and its number is free.
    fn release(&mut self, team: u32) {
        let unused = self.get(team).is_some_and(|r| r.owner.is_none() && r.holders == 0);
        let Some(record) = self.records.get_mut(team as usize).filter(|_| unused).and_then(Option::take) else {
            return;
        };
        self.by_name.remove(&record.name);
        self.free.push(team);
    }

    /// Records in use.
    pub fn len(&self) -> usize {
        self.by_name.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_name.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use pumbo_text::NamedColor;

    use super::*;
    use crate::api::{PlayerId, Tag, Text};

    fn v() -> PlayerId {
        PlayerId::new(0, 1)
    }

    fn tag(prefix: &str) -> Tag {
        let text = |s: &str| Text::new(s).expect("a text");
        Tag { prefix: text(prefix), suffix: text(""), color: NamedColor::White }
    }

    #[test]
    fn first_operation_creates_later_ones_update() {
        let mut records = TeamRecords::default();
        let alfa = records.of(PlayerId::new(1, 1), "Alfa");
        let mut teams = Teams::default();
        let mut out = Vec::new();
        teams.diff(v(), alfa, &mut records, Some(&tag("a")), &mut out);
        teams.diff(v(), alfa, &mut records, Some(&tag("b")), &mut out);
        teams.diff(v(), alfa, &mut records, Some(&tag("b")), &mut out);
        assert!(
            matches!(out.as_slice(), [Op::TeamCreate { members, .. }, Op::TeamUpdate { .. }] if *members == ["Alfa"]),
            "{out:?}"
        );
        // A team the server has already (found by a repair) is only updated.
        let beta = records.of(PlayerId::new(2, 1), "Beta");
        let mut found = Teams::default();
        assert_eq!(found.adopt(&mut records, "tb_nbeta"), beta);
        out.clear();
        found.diff(v(), beta, &mut records, Some(&tag("b")), &mut out);
        assert!(matches!(out.as_slice(), [Op::TeamUpdate { .. }]), "{out:?}");
        // A team nobody wants goes whole.
        out.clear();
        teams.diff(v(), alfa, &mut records, None, &mut out);
        assert_eq!(out, [Op::TeamDrop { viewer: v(), team: "tb_nalfa".into() }]);
    }

    #[test]
    fn skipped_member_is_remembered() {
        let mut records = TeamRecords::default();
        let alfa = records.of(PlayerId::new(1, 1), "Alfa");
        let mut teams = Teams::default();
        let mut out = Vec::new();
        teams.diff(v(), alfa, &mut records, Some(&tag("a")), &mut out);
        teams.skip(alfa);
        assert_eq!(teams.left_out(&records).collect::<Vec<_>>(), [("tb_nalfa", "Alfa")]);
        out.clear();
        teams.diff(v(), alfa, &mut records, Some(&tag("a")), &mut out);
        assert_eq!(out, []);
        // A change of the texts still reaches the team, with the member asked for again.
        teams.diff(v(), alfa, &mut records, Some(&tag("b")), &mut out);
        assert!(matches!(out.as_slice(), [Op::TeamUpdate { members, .. }] if *members == ["Alfa"]), "{out:?}");
        assert_eq!(teams.left_out(&records).count(), 0);
    }

    #[test]
    fn team_name_follows_the_nick() {
        let mut records = TeamRecords::default();
        let (alfa, later) = (PlayerId::new(0, 1), PlayerId::new(0, 2));
        let team = records.of(alfa, "Alfa");
        assert_eq!(records.of(alfa, "Alfa"), team);
        assert_eq!(records.get(team).map(|r| (r.name.as_str(), r.owner)), Some(("tb_nalfa", Some(alfa))));
        records.free(alfa);
        assert_eq!(records.number("tb_nalfa"), None, "no client holds it");
        // The same player back on the server gets the same team.
        let back = records.of(later, "Alfa");
        assert_eq!(records.get(back).map(|r| r.name.as_str()), Some("tb_nalfa"));
    }

    #[test]
    fn nicks_that_differ_by_case_get_two_teams() {
        let mut records = TeamRecords::default();
        let (upper, lower, third) = (PlayerId::new(0, 1), PlayerId::new(1, 1), PlayerId::new(2, 1));
        let name = |records: &TeamRecords, team: u32| records.get(team).map(|r| r.name.clone()).unwrap_or_default();
        let team = records.of(upper, "Alfa");
        assert_eq!(name(&records, team), "tb_nalfa");
        let team = records.of(lower, "alfa");
        assert_eq!(name(&records, team), "tb_nalfa_2");
        let team = records.of(third, "ALFA");
        assert_eq!(name(&records, team), "tb_nalfa_3");
        records.free(upper);
        let team = records.of(PlayerId::new(0, 2), "aLFA");
        assert_eq!(name(&records, team), "tb_nalfa");
    }

    #[test]
    fn team_of_a_player_who_left_stays_while_a_client_holds_it() {
        let mut records = TeamRecords::default();
        let alfa = PlayerId::new(1, 1);
        let team = records.of(alfa, "Alfa");
        let mut teams = Teams::default();
        let mut out = Vec::new();
        teams.diff(v(), team, &mut records, Some(&tag("a")), &mut out);
        records.free(alfa);
        // Its name is free for the next player, and the client still gets the drop.
        assert_eq!(records.get(team).map(|r| r.owner), Some(None));
        out.clear();
        teams.diff(v(), team, &mut records, None, &mut out);
        assert_eq!(out, [Op::TeamDrop { viewer: v(), team: "tb_nalfa".into() }]);
        assert!(records.is_empty(), "{records:?}");
    }
}

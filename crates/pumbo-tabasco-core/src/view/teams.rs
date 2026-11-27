//! Teams on the scoreboard of a viewer. A client drops the connection when it
//! is told to take a member out of a team the member is not in (T2), so the
//! view never says that: a member moves by joining another team, which the
//! client does without a word, and a team that nobody wants goes whole.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};

use super::op::Op;
use crate::api::{PlayerId, Tag};

/// The teams one client holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Teams {
    held: BTreeMap<String, Held>,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Held {
    /// The digest of the texts; `None` for a team found on the server whose
    /// texts the view does not know.
    tag: Option<u64>,
    members: BTreeSet<String>,
    /// Members the driver left where they are: in a team of another plugin
    /// or of an admin.
    skipped: BTreeSet<String>,
}

fn digest(tag: &Tag) -> u64 {
    let mut hasher = DefaultHasher::new();
    (tag.prefix.markup(), tag.suffix.markup(), tag.color).hash(&mut hasher);
    hasher.finish()
}

impl Teams {
    /// Brings one team to `wanted` (`None`: no such team). The first
    /// operation on a team creates it, later ones update it.
    pub fn diff(&mut self, viewer: PlayerId, team: &str, wanted: Option<(&Tag, &[String])>, out: &mut Vec<Op>) {
        let Some((tag, members)) = wanted else {
            if self.held.remove(team).is_some() {
                out.push(Op::TeamDrop { viewer, team: team.into() });
            }
            return;
        };
        let now = Some(digest(tag));
        let (team, tag, list) = (team.to_string(), tag.clone(), members.to_vec());
        match self.held.get_mut(&team) {
            None => {
                out.push(Op::TeamCreate { viewer, team: team.clone(), tag, members: list });
                self.held.insert(team.clone(), Held { tag: now, ..Held::default() });
            }
            Some(held) => {
                let missing = members.iter().any(|m| !held.members.contains(m) && !held.skipped.contains(m));
                if held.tag == now && !missing {
                    return;
                }
                out.push(Op::TeamUpdate { viewer, team: team.clone(), tag, members: list });
                held.tag = now;
            }
        }
        for (name, held) in &mut self.held {
            for m in members {
                // Asked for again here; the driver says when it skips it again.
                held.skipped.remove(m);
                if *name == team {
                    held.members.insert(m.clone());
                } else {
                    // The client moved it here without a word.
                    held.members.remove(m);
                }
            }
        }
    }

    /// A team the server has, with texts the view does not know: the first
    /// operation on it is an update.
    pub fn adopt(&mut self, team: &str) {
        self.held.entry(team.into()).or_default().tag = None;
    }

    /// The driver left `member` out of `team`.
    pub fn skip(&mut self, team: &str, member: &str) {
        if let Some(held) = self.held.get_mut(team) {
            held.members.remove(member);
            held.skipped.insert(member.into());
        }
    }

    /// The driver added `member`, left out before, to `team`.
    pub fn rejoin(&mut self, team: &str, member: &str) {
        if let Some(held) = self.held.get_mut(team)
            && held.skipped.remove(member)
        {
            held.members.insert(member.into());
        }
    }

    pub fn holds(&self, team: &str) -> bool {
        self.held.contains_key(team)
    }

    /// The teams held, with their members.
    pub fn list(&self) -> Vec<(String, Vec<String>)> {
        self.held.iter().map(|(name, held)| (name.clone(), held.members.iter().cloned().collect())).collect()
    }

    pub fn skipped(&self, team: &str) -> Vec<String> {
        self.held.get(team).map(|h| h.skipped.iter().cloned().collect()).unwrap_or_default()
    }

    /// Every member left out, with his team.
    pub fn left_out(&self) -> impl Iterator<Item = (&str, &str)> {
        self.held.iter().flat_map(|(team, held)| held.skipped.iter().map(move |m| (team.as_str(), m.as_str())))
    }
}

/// Names of name tag teams: `tb_n` and the nick in lower case, the same for
/// every viewer and again when the player comes back. Nicks that differ only
/// by case get `_2`, `_3`, … in the order they came.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TeamNames {
    names: BTreeMap<PlayerId, String>,
}

impl TeamNames {
    pub fn name(&mut self, player: PlayerId, nick: &str) -> String {
        if let Some(name) = self.names.get(&player) {
            return name.clone();
        }
        let base = format!("tb_n{}", nick.to_lowercase());
        let mut name = base.clone();
        for n in 2_u32.. {
            if !self.names.values().any(|taken| *taken == name) {
                break;
            }
            name = format!("{base}_{n}");
        }
        self.names.insert(player, name.clone());
        name
    }

    pub fn owner(&self, team: &str) -> Option<PlayerId> {
        self.names.iter().find(|(_, name)| *name == team).map(|(id, _)| *id)
    }

    /// The player left; its name is free for the next one.
    pub fn free(&mut self, player: PlayerId) -> Option<String> {
        self.names.remove(&player)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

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

    fn names(members: &[&str]) -> Vec<String> {
        members.iter().map(|m| m.to_string()).collect()
    }

    /// Who is in which team on a client after the operations: a member that
    /// joins a team leaves its old one, a team that goes takes its members.
    fn client(ops: &[Op]) -> BTreeMap<String, String> {
        let mut team_of = BTreeMap::new();
        for op in ops {
            match op {
                Op::TeamCreate { team, members, .. } | Op::TeamUpdate { team, members, .. } => {
                    for m in members {
                        team_of.insert(m.clone(), team.clone());
                    }
                }
                Op::TeamDrop { team, .. } => team_of.retain(|_, t| t != team),
                _ => {}
            }
        }
        team_of
    }

    #[test]
    fn moving_a_member_never_removes() {
        let mut teams = Teams::default();
        let mut out = Vec::new();
        teams.diff(v(), "tb_na", Some((&tag("a"), &names(&["Alfa", "Beta"]))), &mut out);
        // Beta goes to team b, and team a keeps only Alfa.
        teams.diff(v(), "tb_nb", Some((&tag("b"), &names(&["Beta"]))), &mut out);
        teams.diff(v(), "tb_na", Some((&tag("a"), &names(&["Alfa"]))), &mut out);
        let team_of = client(&out);
        assert_eq!(team_of.get("Beta").map(String::as_str), Some("tb_nb"));
        assert_eq!(team_of.get("Alfa").map(String::as_str), Some("tb_na"));
        assert_eq!(out.len(), 2, "{out:?}");
        // A team nobody wants goes whole.
        out.clear();
        teams.diff(v(), "tb_na", None, &mut out);
        assert_eq!(out, [Op::TeamDrop { viewer: v(), team: "tb_na".into() }]);
    }

    #[test]
    fn first_operation_creates_later_ones_update() {
        let mut teams = Teams::default();
        let mut out = Vec::new();
        teams.diff(v(), "tb_nalfa", Some((&tag("a"), &names(&["Alfa"]))), &mut out);
        teams.diff(v(), "tb_nalfa", Some((&tag("b"), &names(&["Alfa"]))), &mut out);
        teams.diff(v(), "tb_nalfa", Some((&tag("b"), &names(&["Alfa"]))), &mut out);
        assert!(matches!(out.as_slice(), [Op::TeamCreate { .. }, Op::TeamUpdate { .. }]), "{out:?}");
        // A team the server has already (found by a repair) is only updated.
        let mut found = Teams::default();
        found.adopt("tb_nbeta");
        out.clear();
        found.diff(v(), "tb_nbeta", Some((&tag("b"), &names(&["Beta"]))), &mut out);
        assert!(matches!(out.as_slice(), [Op::TeamUpdate { .. }]), "{out:?}");
    }

    #[test]
    fn skipped_member_is_remembered() {
        let mut teams = Teams::default();
        let mut out = Vec::new();
        teams.diff(v(), "tb_nalfa", Some((&tag("a"), &names(&["Alfa"]))), &mut out);
        teams.skip("tb_nalfa", "Alfa");
        assert_eq!(teams.skipped("tb_nalfa"), ["Alfa"]);
        out.clear();
        teams.diff(v(), "tb_nalfa", Some((&tag("a"), &names(&["Alfa"]))), &mut out);
        assert_eq!(out, []);
        // A change of the texts still reaches the team, with the member asked for again.
        teams.diff(v(), "tb_nalfa", Some((&tag("b"), &names(&["Alfa"]))), &mut out);
        assert!(matches!(out.as_slice(), [Op::TeamUpdate { members, .. }] if *members == ["Alfa"]), "{out:?}");
        assert_eq!(teams.skipped("tb_nalfa"), Vec::<String>::new());
    }

    #[test]
    fn team_name_follows_the_nick() {
        let mut names = TeamNames::default();
        let (alfa, later) = (PlayerId::new(0, 1), PlayerId::new(0, 2));
        assert_eq!(names.name(alfa, "Alfa"), "tb_nalfa");
        assert_eq!(names.name(alfa, "Alfa"), "tb_nalfa");
        assert_eq!(names.owner("tb_nalfa"), Some(alfa));
        names.free(alfa);
        assert_eq!(names.owner("tb_nalfa"), None);
        // The same player back on the server gets the same team.
        assert_eq!(names.name(later, "Alfa"), "tb_nalfa");
    }

    #[test]
    fn nicks_that_differ_by_case_get_two_teams() {
        let mut names = TeamNames::default();
        let (upper, lower, third) = (PlayerId::new(0, 1), PlayerId::new(1, 1), PlayerId::new(2, 1));
        assert_eq!(names.name(upper, "Alfa"), "tb_nalfa");
        assert_eq!(names.name(lower, "alfa"), "tb_nalfa_2");
        assert_eq!(names.name(third, "ALFA"), "tb_nalfa_3");
        names.free(upper);
        assert_eq!(names.name(PlayerId::new(0, 2), "aLFA"), "tb_nalfa");
    }
}

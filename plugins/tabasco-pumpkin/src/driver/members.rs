//! The one way a player joins a team of TabascoUI.
//! A client drops the connection when a team loses a member it holds in
//! another team, and a team of another plugin or of an admin may let its
//! member go at any time. So a player such a team holds, on the board of any
//! world or on the board of the viewer, is left where he is; the core learns
//! of it, the log names him once, and every 5 s the players left out join
//! their team again once nobody else holds them. A few microseconds pass
//! between the look and the add: a team that takes the player in between is
//! not seen.
//!
//! The members go to the client only. Pumpkin 0.3.0 takes an entry out of
//! the team the server has it in before every join, with a packet; a team
//! of a world board moves the entry on every client of the world, also on a
//! client with a board of its own, and that board stays as it was. So a join
//! there (of another plugin, or a team of TabascoUI the core names anew)
//! would send a leave the client refuses. Right after a join the team is
//! updated, and on 0.3.0 `update-team` makes the server forget the members
//! (it builds the team again without them): the server holds no entry in a
//! team of TabascoUI, so no join sends such a leave.

use std::collections::BTreeSet;

use pumbo_common::id::Uuid;
use tabasco_core::api::PlayerId;
use tabasco_core::view::mirror::line_of;

use super::host::{Board, Host, Level, TeamLook};
use super::state::{Shared, with};

/// The adds of one run of operations: the worlds are read once, and the
/// members left out wait for the core.
#[derive(Debug, Default)]
pub struct Adds {
    worlds: Option<Vec<String>>,
    /// Viewer, team, member, and the team that holds the member.
    left_out: Vec<(PlayerId, String, String, String)>,
}

impl Adds {
    /// `members` join `team` on the board of `viewer`, whose UUID is `uuid`
    /// (each through [`add`]), then the team gets `look` with an update,
    /// which also makes the server forget them.
    pub fn join(
        &mut self,
        host: &mut impl Host,
        (viewer, uuid): (PlayerId, Uuid),
        team: &str,
        members: &[String],
        look: &TeamLook,
    ) {
        let worlds = self.worlds.get_or_insert_with(|| host.worlds());
        for member in members {
            if let Some(other) = add(host, worlds, uuid, team, member) {
                self.left_out.push((viewer, team.into(), member.clone(), other));
            }
        }
        host.team_update(&Board::Player(uuid), team, look);
    }

    /// The core learns which members were left out; the log names each one
    /// once, until he is back.
    pub fn report(self, state: &Shared, host: &mut impl Host) {
        if self.left_out.is_empty() {
            return;
        }
        let lines = with(state, host, |s| {
            let mut lines = Vec::new();
            for (viewer, team, member, other) in self.left_out {
                s.core.skip(viewer, &team, &member);
                if !s.left_out.insert(member.clone()) {
                    continue;
                }
                lines.push(match line_of(&team, &member) {
                    Some(n) => format!(
                        "TabascoUI: the team {other} of another plugin or of an admin holds the entry of \
                         scoreboard line {}; that line shows as the team draws it until the team lets it go",
                        u16::from(n) + 1
                    ),
                    None => format!(
                        "TabascoUI: {member} is in the team {other} of another plugin or of an admin; \
                         his name tag stays as that team shows it until he leaves it"
                    ),
                });
            }
            lines
        });
        for line in lines.unwrap_or_default() {
            host.log(Level::Info, &line);
        }
    }
}

/// Adds `member` to `team` on the board of `viewer`, unless a team outside
/// TabascoUI holds him on that board or on the board of a world; that
/// team, when one does. The caller has the server forget him right after.
pub fn add(host: &mut impl Host, worlds: &[String], viewer: Uuid, team: &str, member: &str) -> Option<String> {
    let boards = std::iter::once(Board::Player(viewer)).chain(worlds.iter().cloned().map(Board::World));
    let other = boards.filter_map(|board| host.team_of(&board, member)).find(|t| !t.starts_with("tb_"));
    if other.is_none() {
        host.team_add(&Board::Player(viewer), team, member);
    }
    other
}

/// Every 5 s from the tick task: members left out join their team again
/// once no other team holds them.
pub fn check(state: &Shared, host: &mut impl Host) {
    let left = with(state, host, |s| {
        let roster = s.core.roster();
        let uuid = |viewer| roster.get(viewer).map(|p| p.uuid);
        let left = s.core.skipped().into_iter();
        left.filter_map(|(viewer, team, member)| Some((viewer, uuid(viewer)?, team, member))).collect::<Vec<_>>()
    });
    let left = left.unwrap_or_default();
    if left.is_empty() {
        return;
    }
    let worlds = host.worlds();
    let mut back = Vec::new();
    for (viewer, uuid, team, member) in left {
        if add(host, &worlds, uuid, &team, &member).is_none() {
            host.team_forget(&Board::Player(uuid), &team);
            back.push((viewer, uuid, team, member));
        }
    }
    with(state, host, |s| {
        for (viewer, _, team, member) in back {
            s.core.rejoin(viewer, &team, &member);
        }
        let still: BTreeSet<String> = s.core.skipped().into_iter().map(|(_, _, member)| member).collect();
        s.left_out.retain(|member| still.contains(member));
    });
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use pumbo_common::id::Uuid;
    use pumbo_text::NamedColor;
    use tabasco_core::api::Text;

    use crate::driver::dump::compare;
    use crate::driver::host::{Board, HostBoards, TeamLook};
    use crate::testing::FakeHost;
    use crate::testing::client_model::Packet;
    use crate::testing::fake_perms::FakePerms;
    use crate::testing::scenario::Stack;

    const OVERWORLD: &str = "minecraft:overworld";

    fn world() -> Board {
        Board::World(OVERWORLD.into())
    }

    /// A team as `/team add` makes it.
    fn plain() -> TeamLook {
        let empty = Text::new("").expect("a text");
        TeamLook { prefix: empty.clone(), suffix: empty, color: NamedColor::White }
    }

    /// The shipped files, ranks from PumboPerms, Alfa and Beta online.
    fn stack() -> Stack {
        let mut stack = Stack::shipped();
        let mut perms = FakePerms::default();
        perms.rank("Alfa", "&c[Admin] ", 100);
        perms.rank("Beta", "&6[VIP] ", 10);
        stack.host.perms = Some(perms);
        stack.host.join("Alfa");
        stack.host.join("Beta");
        stack.calm();
        stack
    }

    fn broken(stack: &Stack) -> Vec<String> {
        stack.host.clients().flat_map(|(_, client)| client.broken.clone()).collect()
    }

    /// The team `nick` is in on the client of each player online.
    fn team_of(stack: &Stack, nick: &str) -> Vec<(String, Option<String>)> {
        let players: Vec<(Uuid, String)> = stack.host.online().map(|p| (p.facts.uuid, p.facts.name.clone())).collect();
        players
            .into_iter()
            .map(|(uuid, name)| (name, stack.host.client(uuid).team_of(nick).map(String::from)))
            .collect()
    }

    /// Lines of the plugin about players it left in a team of another.
    fn left_out_lines(stack: &Stack) -> Vec<String> {
        stack.host.log.iter().filter(|(_, line)| line.contains("another plugin")).map(|(_, l)| l.clone()).collect()
    }

    /// Team packets sent since `from`, one line each, receivers by nick.
    fn team_packets(host: &FakeHost, from: usize) -> String {
        let nick =
            |uuid: &Uuid| host.online().find(|p| p.facts.uuid == *uuid).map_or("?".into(), |p| p.facts.name.clone());
        let mut out = String::new();
        for (to, packet) in host.sent().get(from..).unwrap_or_default() {
            let line = match packet {
                Packet::TeamCreate { team, look, members } => {
                    format!("create {team} {:?} with [{}]", look.prefix.plain_text(), members.join(", "))
                }
                Packet::TeamUpdate { team, look } => format!("update {team} {:?}", look.prefix.plain_text()),
                Packet::TeamJoin { team, members } => format!("{} joins {team}", members.join(", ")),
                Packet::TeamLeave { team, members } => format!("{} leaves {team}", members.join(", ")),
                Packet::TeamRemove { team } => format!("remove {team}"),
                _ => continue,
            };
            out.push_str(&format!("{}: {line}\n", nick(to)));
        }
        out
    }

    /// The run against `tests/golden/<name>.txt`.
    fn golden(name: &str, run: &str) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(format!("{name}.txt"));
        let kept = fs::read_to_string(&path).unwrap_or_default();
        assert!(kept == run, "{} differs; the run gave:\n{run}", path.display());
    }

    #[test]
    fn join_prefix_change_leave_never_breaks_a_client() {
        let mut stack = stack();
        let mut run = String::from("# Alfa joins the team red of the console, gets a new rank and leaves red.\n");
        let mut part = |stack: &mut Stack, heading: &str, act: &dyn Fn(&mut Stack)| {
            let from = stack.host.sent().len();
            act(stack);
            run.push_str(&format!("## {heading}\n{}", team_packets(&stack.host, from)));
        };
        part(&mut stack, "team add red, team join red Alfa", &|s| {
            s.host.team_create(&world(), "red", &plain());
            s.host.team_add(&world(), "red", "Alfa");
        });
        part(&mut stack, "a new rank for Alfa", &|s| {
            if let Some(perms) = s.host.perms.as_mut() {
                perms.rank("Alfa", "&a[Mod] ", 50);
            }
            s.ticks(120);
        });
        part(&mut stack, "team leave Alfa", &|s| s.host.foreign_team_leave(&world(), "red", "Alfa"));
        part(&mut stack, "within 5 s", &|s| s.ticks(100));
        assert_eq!(broken(&stack), Vec::<String>::new());
        let back = vec![("Alfa".to_string(), Some("tb_nalfa".to_string())), ("Beta".into(), Some("tb_nalfa".into()))];
        assert_eq!(team_of(&stack, "Alfa"), back);
        golden("team_commands", &run);
    }

    #[test]
    fn player_in_a_foreign_team_is_left_alone() {
        let mut stack = stack();
        let beta = FakeHost::uuid_of("Beta");
        // Gamma is in a team of the console before he joins; another plugin
        // puts Alfa into its own team on the scoreboard of Beta.
        stack.host.team_create(&world(), "red", &plain());
        stack.host.team_add(&world(), "red", "Gamma");
        stack.host.team_create(&Board::Player(beta), "blue", &plain());
        stack.host.team_add(&Board::Player(beta), "blue", "Alfa");
        stack.host.join("Gamma");
        if let Some(perms) = stack.host.perms.as_mut() {
            perms.rank("Alfa", "&a[Mod] ", 50);
        }
        stack.ticks(120);
        assert_eq!(broken(&stack), Vec::<String>::new());
        let red = Some("red".to_string());
        assert_eq!(
            team_of(&stack, "Gamma"),
            [("Alfa".into(), red.clone()), ("Beta".into(), red.clone()), ("Gamma".into(), red)]
        );
        let alfa = team_of(&stack, "Alfa");
        assert_eq!(alfa.get(1), Some(&("Beta".to_string(), Some("blue".to_string()))), "{alfa:?}");
        assert_eq!(alfa.first(), Some(&("Alfa".to_string(), Some("tb_nalfa".to_string()))), "{alfa:?}");
        // Each one is named once, and the mirror knows the server does not hold them.
        let lines = left_out_lines(&stack);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines.iter().any(|l| l.contains("Gamma") && l.contains("red")), "{lines:?}");
        assert!(lines.iter().any(|l| l.contains("Alfa") && l.contains("blue")), "{lines:?}");
        let held = {
            let s = stack.state.borrow();
            let id = s.core.roster().id_of(beta).expect("online");
            s.core.dump(id).expect("a client")
        };
        assert_eq!(compare(&held, &stack.host, beta), (vec![], vec![]));
    }

    #[test]
    fn skipped_member_returns_when_the_foreign_team_is_gone() {
        let mut stack = stack();
        let beta = FakeHost::uuid_of("Beta");
        stack.host.team_create(&world(), "red", &plain());
        stack.host.team_add(&world(), "red", "Gamma");
        stack.host.team_create(&Board::Player(beta), "blue", &plain());
        stack.host.team_add(&Board::Player(beta), "blue", "Alfa");
        stack.host.join("Gamma");
        if let Some(perms) = stack.host.perms.as_mut() {
            perms.rank("Alfa", "&a[Mod] ", 50);
        }
        stack.ticks(120);
        // `team empty red` of the console, and the other plugin drops its team.
        stack.host.foreign_team_leave(&world(), "red", "Gamma");
        stack.host.team_remove(&Board::Player(beta), "blue");
        let mut ticks = 0;
        let home = |stack: &Stack| {
            team_of(stack, "Gamma").iter().all(|(_, team)| team.as_deref() == Some("tb_ngamma"))
                && stack.host.client(beta).team_of("Alfa") == Some("tb_nalfa")
        };
        while !home(&stack) && ticks < 200 {
            stack.ticks(1);
            ticks += 1;
        }
        assert!(
            ticks <= 100,
            "back after {ticks} ticks: {:?}, {:?}",
            team_of(&stack, "Gamma"),
            team_of(&stack, "Alfa")
        );
        assert_eq!(broken(&stack), Vec::<String>::new());
    }

    /// Every member a team of TabascoUI gets comes through `add`, the
    /// one after an update of the team too: no way around the check.
    #[test]
    fn readd_goes_through_the_same_check() {
        fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
            let mut entries: Vec<_> = fs::read_dir(dir).map(|d| d.filter_map(Result::ok).collect()).unwrap_or_default();
            entries.sort_by_key(|e| e.path());
            for entry in entries {
                let path = entry.path();
                if path.is_dir() {
                    sources(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push((path.display().to_string(), fs::read_to_string(&path).unwrap_or_default()));
                }
            }
        }
        let mut files = Vec::new();
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src/driver"), &mut files);
        assert!(files.len() > 10, "{files:?}");
        let mut calls = Vec::new();
        for (path, text) in &files {
            let code = text.split("#[cfg(test)]").next().unwrap_or_default();
            calls.extend(
                code.match_indices(".team_add(").map(|_| path.rsplit('/').next().unwrap_or_default().to_string()),
            );
        }
        assert_eq!(calls, ["members.rs"], "one call that adds a member to a team");
    }
}

//! The scoreboard of a player, on his own board of the server (`ARCHITEKTURA`
//! §3.6, §5.4, T1): the objective `tb_sb` (`tb_sb2`, … after a repair) in the
//! sidebar slot of the client, and for each line a team `tb_l<n>` whose prefix
//! is the text and whose one member is the entry `§<n>`, with the score
//! `15 - n`. A new connection gets an empty board, and the core builds the
//! scoreboard of a player who comes back from nothing. A changed text updates
//! the team of its line; the server forgets the members of a team on an
//! update (T1), so the entry joins it again, through the one way a member
//! joins a team.

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::{PlayerId, Text};
use pumbo_tabasco_core::view::mirror::line;
use pumbo_text::NamedColor;

use super::host::{Board, Host, TeamLook};
use super::members::Adds;

/// The objective, shown in the sidebar slot.
pub fn open(host: &mut impl Host, player: Uuid, objective: &str, title: &Text) {
    let board = Board::Player(player);
    host.objective_add(&board, objective, title);
    host.sidebar_show(&board, objective);
}

/// Line `n` with `text`, line 0 at the top; a `new` one gets its team and score.
pub fn set_line(
    host: &mut impl Host,
    adds: &mut Adds,
    (viewer, player): (PlayerId, Uuid),
    objective: &str,
    n: u8,
    text: Text,
    new: bool,
) {
    let Ok(empty) = Text::new("") else { return };
    let (board, (team, entry)) = (Board::Player(player), line(n));
    let look = TeamLook { prefix: text, suffix: empty, color: NamedColor::White };
    if new {
        host.team_create(&board, &team, &look);
        adds.add(host, viewer, player, &team, &entry);
        host.score_set(&board, &entry, objective, 15 - i32::from(n));
    } else {
        host.team_update(&board, &team, &look);
        adds.add(host, viewer, player, &team, &entry);
    }
}

/// The lines from `keep` up to `had` go.
pub fn resize(host: &mut impl Host, player: Uuid, objective: &str, keep: u8, had: u8) {
    let board = Board::Player(player);
    for (team, entry) in (keep..had).map(line) {
        host.score_remove(&board, &entry, objective);
        host.team_remove(&board, &team);
    }
}

/// The objective and its `lines` lines go.
pub fn close(host: &mut impl Host, player: Uuid, objective: &str, lines: u8) {
    let board = Board::Player(player);
    host.objective_remove(&board, objective);
    for (team, _) in (0..lines).map(line) {
        host.team_remove(&board, &team);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use pumbo_common::id::Uuid;
    use pumbo_tabasco_core::api::Text;
    use pumbo_tabasco_core::api::config::Candidate;
    use pumbo_text::NamedColor;

    use crate::driver::dump::compare;
    use crate::driver::files::SHIPPED;
    use crate::driver::host::{Board, HostBoards, TeamLook};
    use crate::driver::state::with;
    use crate::testing::FakeHost;
    use crate::testing::client_model::Packet;
    use crate::testing::fake_perms::FakePerms;
    use crate::testing::scenario::Stack;

    /// The shipped files with ranks from PumboPerms; nobody online yet.
    fn shipped() -> Stack {
        let mut stack = Stack::shipped();
        let mut perms = FakePerms::default();
        perms.rank("Alfa", "&c[Admin] ", 100);
        perms.rank("Beta", "&6[VIP] ", 10);
        stack.host.perms = Some(perms);
        stack
    }

    /// The same with Alfa and Beta online.
    fn stack() -> Stack {
        let mut stack = shipped();
        stack.host.join("Alfa");
        stack.host.join("Beta");
        stack.calm();
        stack
    }

    fn rank(stack: &mut Stack, nick: &str, prefix: &str) {
        if let Some(perms) = stack.host.perms.as_mut() {
            perms.rank(nick, prefix, 50);
        }
    }

    /// What `/pt dump` finds for a player: what the server lost, what only it has.
    fn dump(stack: &Stack, player: Uuid) -> (Vec<String>, Vec<String>) {
        let held = {
            let s = stack.state.borrow();
            let id = s.core.roster().id_of(player).expect("online");
            s.core.dump(id).expect("a client")
        };
        compare(&held, &stack.host, player)
    }

    fn broken(stack: &Stack) -> Vec<String> {
        stack.host.clients().flat_map(|(_, client)| client.broken.clone()).collect()
    }

    /// `/pt reload` with another `scoreboard.toml`, then time for the switch.
    fn reload(stack: &mut Stack, scoreboard: &str) {
        let files = SHIPPED.iter().map(|(name, text)| (name.to_string(), (*text).to_string()));
        let files = files
            .map(|(name, text)| if name == "scoreboard.toml" { (name, scoreboard.to_string()) } else { (name, text) });
        let done = with(&stack.state, &mut stack.host, |s| s.core.commit(Candidate::from_texts(files)).is_ok());
        assert_eq!(done, Some(true));
        stack.ticks(60);
    }

    /// Packets of scoreboards since `from`, one line each, receivers by nick.
    fn packets(host: &FakeHost, from: usize) -> String {
        let nick =
            |uuid: &Uuid| host.online().find(|p| p.facts.uuid == *uuid).map_or("?".into(), |p| p.facts.name.clone());
        let mut out = String::new();
        for (to, packet) in host.sent().get(from..).unwrap_or_default() {
            let line = match packet {
                Packet::ObjectiveCreate { objective, title } => format!("create {objective} {:?}", title.plain_text()),
                Packet::ObjectiveUpdate { objective, title } => {
                    format!("title of {objective} {:?}", title.plain_text())
                }
                Packet::ObjectiveRemove { objective } => format!("remove {objective}"),
                Packet::DisplaySidebar { objective } => {
                    format!("sidebar shows {}", objective.as_deref().unwrap_or("-"))
                }
                Packet::ScoreSet { entry, objective, value } => format!("{entry} scores {value} on {objective}"),
                Packet::ScoreReset { entry, objective } => format!("{entry} leaves {objective}"),
                Packet::TeamCreate { team, look, members } if team.starts_with("tb_l") => {
                    format!("create {team} {:?} with [{}]", look.prefix.plain_text(), members.join(", "))
                }
                Packet::TeamUpdate { team, look } if team.starts_with("tb_l") => {
                    format!("update {team} {:?}", look.prefix.plain_text())
                }
                Packet::TeamJoin { team, members } if team.starts_with("tb_l") => {
                    format!("{} joins {team}", members.join(", "))
                }
                Packet::TeamRemove { team } if team.starts_with("tb_l") => format!("remove {team}"),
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
    fn server_and_mirror_agree_after_a_line_update() {
        let mut stack = stack();
        let alfa = FakeHost::uuid_of("Alfa");
        assert_eq!(dump(&stack, alfa), (vec![], vec![]));
        rank(&mut stack, "Alfa", "&a[Mod] ");
        stack.ticks(120);
        let shown = stack.host.client(alfa).sidebar_lines().map(|(_, lines)| lines);
        assert_eq!(shown.as_ref().and_then(|lines| lines.first()).map(String::as_str), Some("Rank: [Mod] "));
        // The server forgot the entry with the update of its team (T1); it has it again.
        assert_eq!(dump(&stack, alfa), (vec![], vec![]));
        assert_eq!(broken(&stack), Vec::<String>::new());
    }

    #[test]
    fn rejoin_builds_the_scoreboard_again() {
        let mut stack = stack();
        let alfa = FakeHost::uuid_of("Alfa");
        let before = stack.host.client(alfa).sidebar_lines();
        let wanted = ["Rank: [Admin] ", "", "Online: %server_online%", "Ping: %player_ping% ms"];
        assert_eq!(before, Some(("My server".to_string(), wanted.map(String::from).to_vec())));
        let warnings = stack.host.host_warnings.len();
        // The server gives the new connection an empty scoreboard of its own (T1).
        stack.host.leave(alfa);
        stack.host.join("Alfa");
        stack.calm();
        let client = stack.host.client(alfa);
        assert_eq!(client.sidebar_lines(), before);
        assert_eq!(client.sidebar.as_deref(), Some("tb_sb"));
        assert_eq!(stack.host.host_warnings.get(warnings..), Some(&[][..]), "nothing created twice");
        assert_eq!(dump(&stack, alfa), (vec![], vec![]));
        assert_eq!(broken(&stack), Vec::<String>::new());
    }

    #[test]
    fn golden_scoreboard() {
        let mut stack = shipped();
        let mut run = String::from(
            "# Alfa and Beta join, Alfa gets a new rank, the owner reloads a shorter board, Alfa comes back.\n",
        );
        let mut part = |stack: &mut Stack, heading: &str, act: &dyn Fn(&mut Stack)| {
            let from = stack.host.sent().len();
            act(stack);
            run.push_str(&format!("## {heading}\n{}", packets(&stack.host, from)));
        };
        part(&mut stack, "Alfa and Beta join", &|s| {
            s.host.join("Alfa");
            s.host.join("Beta");
            s.calm();
        });
        part(&mut stack, "a new rank for Alfa", &|s| {
            rank(s, "Alfa", "&a[Mod] ");
            s.ticks(120);
        });
        part(&mut stack, "/pt reload with a new title and two lines", &|s| {
            reload(s, "[[boards]]\ntitle = \"&bLobby\"\nlines = [\"&7Rank: &f{prefix}\", \"&7See you\"]\n");
        });
        part(&mut stack, "Alfa leaves and joins again", &|s| {
            s.host.leave(FakeHost::uuid_of("Alfa"));
            s.host.join("Alfa");
            s.calm();
        });
        assert_eq!(broken(&stack), Vec::<String>::new());
        golden("scoreboard", &run);
    }

    /// The console holds the entry of a line in its team: the line leaves it
    /// there and takes it back once the team lets it go.
    #[test]
    fn skipped_line_entry_returns() {
        let mut stack = stack();
        let alfa = FakeHost::uuid_of("Alfa");
        let world = Board::World("minecraft:overworld".into());
        let empty = Text::new("").expect("a text");
        stack.host.team_create(
            &world,
            "red",
            &TeamLook { prefix: empty.clone(), suffix: empty, color: NamedColor::White },
        );
        stack.host.team_add(&world, "red", "§0");
        rank(&mut stack, "Alfa", "&a[Mod] ");
        stack.ticks(120);
        assert_eq!(stack.host.client(alfa).team_of("§0"), Some("red"));
        assert_eq!(dump(&stack, alfa), (vec![], vec![]), "an entry left out is no loss");
        let named: Vec<&String> = stack.host.log.iter().map(|(_, line)| line).filter(|l| l.contains("red")).collect();
        assert_eq!(named.len(), 1, "{named:?}");
        assert!(named.iter().all(|l| l.contains("scoreboard line 1") && !l.contains('§')), "{named:?}");
        // `team leave` of the console; the next check brings the entry back.
        stack.host.foreign_team_leave(&world, "red", "§0");
        stack.ticks(100);
        assert_eq!(stack.host.client(alfa).team_of("§0"), Some("tb_l0"));
        assert_eq!(dump(&stack, alfa), (vec![], vec![]));
        assert_eq!(broken(&stack), Vec::<String>::new());
    }
}

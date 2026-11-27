//! Operations of the core as calls of the server (`ARCHITEKTURA` §5.4).

use std::cell::RefCell;

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::{Tag, Text};
use pumbo_tabasco_core::view::Op;
use pumbo_text::NamedColor;

use super::host::{Board, Host, TeamLook};
use super::members::Adds;
use super::state::State;

/// Carries out operations, each for the player of its UUID. Members join
/// teams through [`Adds`]: the core learns of those left out.
pub fn run(state: &RefCell<State>, host: &mut impl Host, calls: Vec<(Uuid, Op)>) {
    let mut adds = Adds::default();
    for (uuid, op) in calls {
        one(host, &mut adds, uuid, op);
    }
    adds.report(state, host);
}

fn look(tag: &Tag) -> TeamLook {
    TeamLook { prefix: tag.prefix.clone(), suffix: tag.suffix.clone(), color: tag.color }
}

/// The team and the fake entry of a sidebar line: `tb_l0` with `§0`, …
fn line(line: u8) -> (String, String) {
    (format!("tb_l{line}"), format!("§{line:x}"))
}

fn one(host: &mut impl Host, adds: &mut Adds, uuid: Uuid, op: Op) {
    let board = Board::Player(uuid);
    match op {
        Op::HeaderFooter { header, footer, .. } => host.header_footer(uuid, &header, &footer),
        Op::TabName { name, .. } => host.tab_name(uuid, name.as_ref()),
        Op::TabOrder { order, .. } => host.tab_order(uuid, order),
        Op::TeamCreate { viewer, team, tag, members } => {
            host.team_create(&board, &team, &look(&tag));
            for member in &members {
                adds.add(host, viewer, uuid, &team, member);
            }
        }
        // The server forgets the members on an update (T1).
        Op::TeamUpdate { viewer, team, tag, members } => {
            host.team_update(&board, &team, &look(&tag));
            for member in &members {
                adds.add(host, viewer, uuid, &team, member);
            }
        }
        Op::TeamDrop { team, .. } => host.team_remove(&board, &team),
        Op::SidebarOpen { objective, title, .. } => {
            host.objective_add(&board, &objective, &title);
            host.sidebar_show(&board, &objective);
        }
        Op::SidebarTitle { objective, title, .. } => host.objective_title(&board, &objective, &title),
        Op::SidebarLine { viewer, objective, line: n, text, new } => {
            let Ok(empty) = Text::new("") else { return };
            let (team, entry) = line(n);
            let look = TeamLook { prefix: text, suffix: empty, color: NamedColor::White };
            if new {
                host.team_create(&board, &team, &look);
                adds.add(host, viewer, uuid, &team, &entry);
                // Line 0 at the top: the highest score.
                host.score_set(&board, &entry, &objective, 15 - i32::from(n));
            } else {
                host.team_update(&board, &team, &look);
                adds.add(host, viewer, uuid, &team, &entry);
            }
        }
        Op::SidebarResize { objective, keep, had, .. } => {
            for n in keep..had {
                let (team, entry) = line(n);
                host.score_remove(&board, &entry, &objective);
                host.team_remove(&board, &team);
            }
        }
        Op::SidebarClose { objective, lines, .. } => {
            host.objective_remove(&board, &objective);
            for n in 0..lines {
                host.team_remove(&board, &line(n).0);
            }
        }
        Op::ActionBar { text, .. } => host.action_bar(uuid, &text),
        Op::Message { text, .. } => host.system_message(uuid, &text),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use pumbo_common::id::Uuid;
    use pumbo_tabasco_core::api::config::Candidate;

    use crate::driver::state::State;
    use crate::testing::FakeHost;
    use crate::testing::client_model::Packet;
    use crate::testing::scenario::Stack;

    const NETHER: &str = "minecraft:the_nether";
    const OVERWORLD: &str = "minecraft:overworld";

    /// The plugin with its modules on a fake server, names in brackets.
    fn stack() -> Stack {
        let stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        let tablist = "header = []\nfooter = []\nname = \"[{name}]\"\nsort-by = \"\"\n";
        let files = [
            ("tablist.toml".into(), tablist.into()),
            ("config.toml".into(), "[features]\nnametags = false\nsidebar = false\n".into()),
        ];
        state.core.commit(Candidate::from_texts(files)).expect("configured");
        *stack.state.borrow_mut() = state;
        stack
    }

    /// Entries and names sent since `from`, one line each, players by nick.
    fn packets(host: &FakeHost, from: usize, players: &[(Uuid, &str)]) -> String {
        let nick = |uuid: &Uuid| players.iter().find(|(u, _)| u == uuid).map_or("?", |(_, n)| n);
        let mut out = String::new();
        for (to, packet) in host.sent().get(from..).unwrap_or_default() {
            let line = match packet {
                Packet::InfoAdd { player, .. } => format!("entry of {}", nick(player)),
                Packet::InfoRemove { players } => {
                    format!("{} removed", players.iter().map(nick).collect::<Vec<_>>().join(", "))
                }
                Packet::InfoName { player, name } => {
                    format!("name of {}: {}", nick(player), name.as_ref().map_or("-".into(), |n| n.plain_text()))
                }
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

    /// Alfa and Beta in the overworld, Gamma somewhere, Delta in the nether.
    fn four(stack: &mut Stack, gamma: &str) -> Vec<(Uuid, &'static str)> {
        let players: Vec<(Uuid, &str)> =
            ["Alfa", "Beta", "Gamma", "Delta"].into_iter().map(|n| (stack.host.join(n), n)).collect();
        stack.host.change_world(players[3].0, NETHER);
        stack.host.change_world(players[2].0, gamma);
        stack.calm();
        players
    }

    /// What a step of the run sent, under a heading.
    fn part(stack: &Stack, heading: &str, from: usize, players: &[(Uuid, &str)]) -> String {
        format!("## {heading}\n{}", packets(&stack.host, from, players))
    }

    #[test]
    fn golden_world_change() {
        let mut stack = stack();
        let players = four(&mut stack, OVERWORLD);
        let mut run = String::from("# Gamma goes from the overworld to the nether, where Delta is.\n");
        let from = stack.host.sent().len();
        stack.host.change_world(players[2].0, NETHER);
        run.push_str(&part(&stack, "at once", from, &players));
        let from = stack.host.sent().len();
        stack.ticks(20);
        run.push_str(&part(&stack, "within 1 s", from, &players));
        let from = stack.host.sent().len();
        stack.ticks(100);
        run.push_str(&part(&stack, "later", from, &players));
        golden("world_change", &run);
    }

    #[test]
    fn golden_respawn() {
        let mut stack = stack();
        let players = four(&mut stack, NETHER);
        let mut run = String::from("# Gamma dies in the nether and respawns in the overworld.\n");
        let from = stack.host.sent().len();
        stack.host.respawn(players[2].0, OVERWORLD);
        run.push_str(&part(&stack, "at once", from, &players));
        let from = stack.host.sent().len();
        stack.ticks(20);
        run.push_str(&part(&stack, "within 1 s", from, &players));
        let from = stack.host.sent().len();
        stack.ticks(100);
        run.push_str(&part(&stack, "later", from, &players));
        golden("respawn", &run);
    }
}

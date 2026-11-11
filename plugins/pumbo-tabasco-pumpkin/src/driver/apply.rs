//! Operations of the core as calls of the server (`ARCHITEKTURA` §5.4).

use std::cell::RefCell;

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::{Tag, Text};
use pumbo_tabasco_core::view::Op;
use pumbo_text::NamedColor;

use super::bars;
use super::host::{Board, Host, TeamLook};
use super::state::State;

/// Carries out operations, each for the player of its UUID.
pub fn run(state: &RefCell<State>, host: &mut impl Host, calls: Vec<(Uuid, Op)>) {
    for (uuid, op) in calls {
        one(state, host, uuid, op);
    }
}

fn look(tag: &Tag) -> TeamLook {
    TeamLook { prefix: tag.prefix.clone(), suffix: tag.suffix.clone(), color: tag.color }
}

/// The team and the fake entry of a sidebar line: `tb_l0` with `§0`, …
fn line(line: u8) -> (String, String) {
    (format!("tb_l{line}"), format!("§{line:x}"))
}

fn one(state: &RefCell<State>, host: &mut impl Host, uuid: Uuid, op: Op) {
    let board = Board::Player(uuid);
    match op {
        Op::HeaderFooter { header, footer, .. } => host.header_footer(uuid, &header, &footer),
        Op::TabName { name, .. } => host.tab_name(uuid, name.as_ref()),
        Op::TabOrder { order, .. } => host.tab_order(uuid, order),
        Op::TeamCreate { team, tag, members, .. } => {
            host.team_create(&board, &team, &look(&tag));
            for member in &members {
                host.team_add(&board, &team, member);
            }
        }
        // The server forgets the members on an update (T1).
        Op::TeamUpdate { team, tag, members, .. } => {
            host.team_update(&board, &team, &look(&tag));
            for member in &members {
                host.team_add(&board, &team, member);
            }
        }
        Op::TeamDrop { team, .. } => host.team_remove(&board, &team),
        Op::SidebarOpen { objective, title, .. } => {
            host.objective_add(&board, &objective, &title);
            host.sidebar_show(&board, &objective);
        }
        Op::SidebarTitle { objective, title, .. } => host.objective_title(&board, &objective, &title),
        Op::SidebarLine { objective, line: n, text, new, .. } => {
            let Ok(empty) = Text::new("") else { return };
            let (team, entry) = line(n);
            let look = TeamLook { prefix: text, suffix: empty, color: NamedColor::White };
            if new {
                host.team_create(&board, &team, &look);
                host.team_add(&board, &team, &entry);
                // Line 0 at the top: the highest score.
                host.score_set(&board, &entry, &objective, 15 - i32::from(n));
            } else {
                host.team_update(&board, &team, &look);
                host.team_add(&board, &team, &entry);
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
        Op::BarShow { viewer, index, bar } => bars::show(state, host, viewer, uuid, index, &bar),
        Op::BarSet { viewer, index, title, progress, look } => {
            bars::set(state, host, viewer, index, title, progress, look);
        }
        Op::BarHide { viewer, index } => bars::hide(state, host, viewer, index),
        Op::ActionBar { text, .. } => host.action_bar(uuid, &text),
        Op::Message { text, .. } => host.system_message(uuid, &text),
    }
}

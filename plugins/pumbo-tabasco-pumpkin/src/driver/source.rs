//! Where values come from (`ARCHITEKTURA` §7): every question goes to one
//! source, by its namespace and the state of the links at that moment. Until
//! PumboPerms has its own link, everything goes to PumpkinPIE.

use std::cell::RefCell;

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::values::Placeholder;
use pumbo_tabasco_core::api::{ValueReply, ValueRequest};
use pumbo_tabasco_core::roster::Roster;

use super::host::Host;
use super::perms_link::PermsLink;
use super::pie_link::PieLink;
use super::state::{State, with};

/// A question with its player as the server knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub placeholder: Placeholder,
    /// UUID and nick; `None` for a value of everyone.
    pub player: Option<(Uuid, String)>,
    /// Only a quiet watch uses it: a missing source is no news for the log.
    pub quiet: bool,
}

/// The sources and what the plugin knows of them.
#[derive(Debug, Default)]
pub struct Links {
    pub pie: PieLink,
    pub perms: PermsLink,
}

/// The questions of a step, with the players read from the roster in the same
/// borrow of the state as the step.
pub fn questions(roster: &Roster, requests: Vec<ValueRequest>) -> Vec<Question> {
    let player = |r: &ValueRequest| r.player.and_then(|id| roster.get(id)).map(|p| (p.uuid, p.name.clone()));
    requests.into_iter().map(|r| Question { player: player(&r), quiet: r.quiet, placeholder: r.placeholder }).collect()
}

/// The answers, in the order of the questions.
pub fn fetch(host: &mut impl Host, links: &mut Links, now_ms: u64, questions: &[Question]) -> Vec<ValueReply> {
    let all: Vec<&Question> = questions.iter().collect();
    links.pie.fetch(host, now_ms, &all)
}

/// From the tick task: the links look for their plugins when it is time.
pub fn check(state: &RefCell<State>, host: &mut impl Host) {
    let now_ms = host.now_us() / 1_000;
    let Some(mut links) = with(state, host, |s| std::mem::take(&mut s.links)) else { return };
    links.pie.check(host, now_ms);
    links.perms.check(host, now_ms);
    with(state, host, |s| s.links = links);
}

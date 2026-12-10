//! Questions in portions that fit the time left in a tick (`ARCHITEKTURA`
//! §3.4). The cost of one question is learnt per namespace from the time the
//! answers took; a portion takes whole players, from 8 to 256 questions.

use std::collections::BTreeMap;

use super::Key;
use crate::api::PlayerId;
use crate::api::values::Placeholder;

/// Questions in one portion, at least and at most.
pub const MIN: usize = 8;
pub const MAX: usize = 256;
/// The cost of a question before anything was measured, in microseconds.
pub const BUILT_IN_US: u32 = 3;
pub const EXTENSION_US: u32 = 15;

/// `player` of `player_ping`; a name without `_` is its own namespace.
pub fn namespace(placeholder: &Placeholder) -> &str {
    placeholder.split().map_or(placeholder.name.as_str(), |(ns, _)| ns)
}

/// Namespaces PumpkinPIE answers itself, and the own one of the plugin: a run
/// from an event handler asks only these.
pub fn built_in(namespace: &str) -> bool {
    matches!(namespace, "player" | "server" | "pie" | "pumbotabasco")
}

/// The cost of one question per namespace, in microseconds.
#[derive(Debug, Default)]
pub struct Costs(BTreeMap<String, u32>);

impl Costs {
    pub fn of(&self, namespace: &str) -> u32 {
        let start = if built_in(namespace) { BUILT_IN_US } else { EXTENSION_US };
        self.0.get(namespace).copied().unwrap_or(start)
    }

    /// The answers to `asked` took `took_us`: each namespace gets its share
    /// by what it was expected to cost, and its cost moves half way there.
    pub fn learn(&mut self, asked: &[Placeholder], took_us: u32) {
        let mut count: BTreeMap<&str, u64> = BTreeMap::new();
        for p in asked {
            *count.entry(namespace(p)).or_default() += 1;
        }
        let expected: u64 = count.iter().map(|(ns, n)| u64::from(self.of(ns)) * n).sum();
        if expected == 0 {
            return;
        }
        for (ns, _) in count {
            let measured = u64::from(took_us) * u64::from(self.of(ns)) / expected;
            let now = u32::try_from((u64::from(self.of(ns)) + measured) / 2).unwrap_or(u32::MAX).max(1);
            self.0.insert(ns.to_string(), now);
        }
    }
}

/// The questions of one portion: rows for everyone first, then player by
/// player, the one asked longest ago first (never asked before all), while
/// the expected cost fits `budget_us`; a player is never split. So when the
/// questions do not fit the time, nobody waits forever.
pub fn pick(due: Vec<(Key, Placeholder, Option<u64>)>, budget_us: u32, costs: &Costs) -> Vec<(Key, Placeholder)> {
    let mut oldest: BTreeMap<Option<PlayerId>, Option<u64>> = BTreeMap::new();
    for (key, _, asked) in &due {
        let at = oldest.entry(key.player).or_insert(*asked);
        *at = (*at).min(*asked);
    }
    let order = |key: &Key| (key.player.is_some(), oldest.get(&key.player).copied().flatten(), key.player);
    let mut due: Vec<(Key, Placeholder)> = due.into_iter().map(|(key, p, _)| (key, p)).collect();
    due.sort_by(|(a, _), (b, _)| (order(a), &a.written).cmp(&(order(b), &b.written)));
    let mut out: Vec<(Key, Placeholder)> = Vec::new();
    let mut spent = 0_u64;
    let mut rows = due.into_iter().peekable();
    while let Some(first) = rows.peek() {
        let player = first.0.player;
        let mut group = Vec::new();
        while let Some(row) = rows.next_if(|(key, _)| key.player == player) {
            group.push(row);
        }
        let cost: u64 = group.iter().map(|(_, p)| u64::from(costs.of(namespace(p)))).sum();
        let fits = spent + cost <= u64::from(budget_us) || out.len() + group.len() <= MIN;
        if !out.is_empty() && (!fits || out.len() + group.len() > MAX) {
            break;
        }
        spent += cost;
        out.extend(group);
    }
    out
}

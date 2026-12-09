//! What the client of one player holds, as far as the view sent it: digests of
//! texts instead of the texts.

use std::collections::BTreeSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::Hasher;

use crate::api::Text;

/// One client, and the entry of its player in the player list of its world.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mirror {
    /// Header and footer together.
    pub header: Option<u64>,
    pub scoreboard: Option<Scoreboard>,
    /// Raised by a repair: the next scoreboard objective gets a name the client
    /// cannot hold already.
    pub repairs: u32,
    pub action_bar: Option<u64>,
    /// When the action bar went last, in milliseconds.
    pub action_bar_ms: u64,
    pub tab_name: Option<u64>,
    pub tab_order: Option<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scoreboard {
    pub objective: String,
    pub title: u64,
    pub lines: Vec<u64>,
    /// Lines whose entry the driver left in a team of another plugin or of
    /// an admin.
    pub skipped: BTreeSet<u8>,
}

/// The team of scoreboard line `n` and its one entry: `tb_l0` with `§0`, …,
/// `tb_l14` with `§e` (`ARCHITEKTURA` §3.6).
pub fn line(n: u8) -> (String, String) {
    (format!("tb_l{n}"), format!("§{n:x}"))
}

/// The line of a team named like the team of a scoreboard line (`tb_l7`).
pub fn line_team(team: &str) -> Option<u8> {
    team.strip_prefix("tb_l")?.parse().ok()
}

/// The line of a team and an entry, when they are those of a scoreboard line.
pub fn line_of(team: &str, entry: &str) -> Option<u8> {
    let n = line_team(team)?;
    (line(n) == (team.to_string(), entry.to_string())).then_some(n)
}

impl Mirror {
    /// The name of the scoreboard objective: `tb_sb`, then `tb_sb2`, `tb_sb3`, …
    /// after repairs.
    pub fn objective(&self) -> String {
        match self.repairs {
            0 => "tb_sb".into(),
            n => format!("tb_sb{}", u64::from(n) + 1),
        }
    }
}

/// The digest of texts, from the digest each text has; equal markup is an
/// equal text.
pub fn digest(texts: &[&Text]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for text in texts {
        hasher.write_u64(text.digest());
    }
    hasher.finish()
}

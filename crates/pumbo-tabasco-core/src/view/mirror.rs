//! What the client of one player holds, as far as the view sent it: digests of
//! texts instead of the texts.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::api::{BarColor, BarStyle, Text};

/// One client, and the entry of its player in the player list of its world.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mirror {
    /// Header and footer together.
    pub header: Option<u64>,
    pub sidebar: Option<Sidebar>,
    /// Raised by a repair: the next sidebar objective gets a name the client
    /// cannot hold already.
    pub repairs: u32,
    /// The bars shown, in the order the client shows them.
    pub bars: Vec<ShownBar>,
    pub action_bar: Option<u64>,
    pub tab_name: Option<u64>,
    pub tab_order: Option<i32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sidebar {
    pub objective: String,
    pub title: u64,
    pub lines: Vec<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownBar {
    pub index: u8,
    pub title: u64,
    pub progress: f32,
    pub look: (BarColor, BarStyle),
}

impl Mirror {
    /// The name of the sidebar objective: `tb_sb`, then `tb_sb2`, `tb_sb3`, …
    /// after repairs.
    pub fn objective(&self) -> String {
        match self.repairs {
            0 => "tb_sb".into(),
            n => format!("tb_sb{}", u64::from(n) + 1),
        }
    }
}

/// The digest of texts; equal markup is an equal text.
pub fn digest(texts: &[&Text]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for text in texts {
        text.markup().hash(&mut hasher);
    }
    hasher.finish()
}

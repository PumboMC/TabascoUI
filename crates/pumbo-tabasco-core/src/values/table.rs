//! One row per placeholder and player, or per placeholder for everyone: what
//! is known of it, when it was asked and how many watched texts use it. Rows
//! survive a commit; a row nobody uses goes at the end of the next commit, and
//! the rows of a player go when the player leaves.

use std::collections::BTreeMap;

use crate::api::PlayerId;
use crate::api::values::{Placeholder, ValueReply};

/// A placeholder for a player; `player` is `None` for a value of everyone.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    /// As written, `%player_ping%`.
    pub written: String,
    pub player: Option<PlayerId>,
}

/// What a placeholder is known to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Known {
    Value(String),
    /// Nobody answers it.
    Unresolved,
}

#[derive(Debug, Clone)]
struct Row {
    placeholder: Placeholder,
    /// `None` while no answer came.
    known: Option<Known>,
    asked_ms: Option<u64>,
    /// A question for it is out.
    out: bool,
    uses: u32,
}

#[derive(Debug, Default)]
pub struct Table {
    rows: BTreeMap<Key, Row>,
}

impl Table {
    /// A watched text uses the row of `key`.
    pub fn take(&mut self, key: Key, placeholder: &Placeholder) {
        let row = self.rows.entry(key).or_insert_with(|| Row {
            placeholder: placeholder.clone(),
            known: None,
            asked_ms: None,
            out: false,
            uses: 0,
        });
        row.uses += 1;
    }

    /// A watched text no longer uses it.
    pub fn give_back(&mut self, key: &Key) {
        if let Some(row) = self.rows.get_mut(key) {
            row.uses = row.uses.saturating_sub(1);
        }
    }

    /// Rows nobody uses go.
    pub fn sweep(&mut self) {
        self.rows.retain(|_, row| row.uses > 0);
    }

    /// The rows of a player who left.
    pub fn forget(&mut self, player: PlayerId) {
        self.rows.retain(|key, _| key.player != Some(player));
    }

    pub fn known(&self, key: &Key) -> Option<&Known> {
        self.rows.get(key)?.known.as_ref()
    }

    /// Rows some text uses whose time has come; they count as asked at `now_ms`.
    pub fn due(&mut self, now_ms: u64, interval_ms: impl Fn(&Placeholder) -> u64) -> Vec<(Key, Placeholder)> {
        let mut out = Vec::new();
        for (key, row) in &mut self.rows {
            let ready = row.asked_ms.is_none_or(|at| now_ms >= at.saturating_add(interval_ms(&row.placeholder)));
            if row.uses > 0 && !row.out && ready {
                row.asked_ms = Some(now_ms);
                row.out = true;
                out.push((key.clone(), row.placeholder.clone()));
            }
        }
        out
    }

    /// An answer; `true` when what is known of the row changed.
    pub fn answer(&mut self, key: &Key, reply: ValueReply) -> bool {
        let Some(row) = self.rows.get_mut(key) else { return false };
        row.out = false;
        let known = match reply {
            ValueReply::Value(value) => Known::Value(value),
            ValueReply::Unresolved => Known::Unresolved,
            ValueReply::Failed => match &row.known {
                Some(_) => return false,
                None => Known::Unresolved,
            },
        };
        row.known.replace(known.clone()) != Some(known)
    }
}

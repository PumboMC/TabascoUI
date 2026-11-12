//! One row per placeholder and player, or per placeholder for everyone: what
//! is known of it, when it was asked and how many watched texts use it. Rows
//! survive a commit; a row nobody uses goes at the end of the next commit, and
//! the rows of a player go when the player leaves.

use std::collections::BTreeMap;

/// "Not yet" is asked again this soon…
pub const LATER_MS: u64 = 1_000;
/// …this many times; then it ends like an error of the source…
pub const LATER_TRIES: u8 = 5;
/// …and a source that keeps saying it is asked this often.
pub const LATER_REST_MS: u64 = 30_000;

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
    /// Uses by watches that are not quiet.
    loud: u32,
    /// "Not yet" answers in a row.
    later: u8,
}

#[derive(Debug, Default)]
pub struct Table {
    rows: BTreeMap<Key, Row>,
}

impl Table {
    /// A watched text uses the row of `key`.
    pub fn take(&mut self, key: Key, placeholder: &Placeholder, quiet: bool) {
        let row = self.rows.entry(key).or_insert_with(|| Row {
            placeholder: placeholder.clone(),
            known: None,
            asked_ms: None,
            out: false,
            uses: 0,
            loud: 0,
            later: 0,
        });
        row.uses += 1;
        row.loud += u32::from(!quiet);
    }

    /// A watched text no longer uses it.
    pub fn give_back(&mut self, key: &Key, quiet: bool) {
        if let Some(row) = self.rows.get_mut(key) {
            row.uses = row.uses.saturating_sub(1);
            row.loud = row.loud.saturating_sub(u32::from(!quiet));
        }
    }

    /// A watch that is not quiet uses the row.
    pub fn loud(&self, key: &Key) -> bool {
        self.rows.get(key).is_some_and(|row| row.loud > 0)
    }

    /// Rows nobody uses go.
    pub fn sweep(&mut self) {
        self.rows.retain(|_, row| row.uses > 0);
    }

    /// The rows of a player who left.
    pub fn forget(&mut self, player: PlayerId) {
        self.rows.retain(|key, _| key.player != Some(player));
    }

    pub fn placeholder(&self, key: &Key) -> Option<&Placeholder> {
        self.rows.get(key).map(|row| &row.placeholder)
    }

    pub fn known(&self, key: &Key) -> Option<&Known> {
        self.rows.get(key)?.known.as_ref()
    }

    /// Rows some text uses whose time has come and that are not asked now,
    /// with the time each was asked last.
    pub fn due(&self, now_ms: u64, interval_ms: impl Fn(&Placeholder) -> u64) -> Vec<(Key, Placeholder, Option<u64>)> {
        let wait = |row: &Row| match row.later {
            0 => interval_ms(&row.placeholder),
            n if n < LATER_TRIES => LATER_MS,
            _ => interval_ms(&row.placeholder).max(LATER_REST_MS),
        };
        let ready = |row: &Row| row.asked_ms.is_none_or(|at| now_ms >= at.saturating_add(wait(row)));
        let due = self.rows.iter().filter(|(_, row)| row.uses > 0 && !row.out && ready(row));
        due.map(|(key, row)| (key.clone(), row.placeholder.clone(), row.asked_ms)).collect()
    }

    /// The rows of `keys` are asked at `now_ms`.
    pub fn ask(&mut self, keys: &[Key], now_ms: u64) {
        for key in keys {
            if let Some(row) = self.rows.get_mut(key) {
                row.asked_ms = Some(now_ms);
                row.out = true;
            }
        }
    }

    /// The row of `key` is asked again soon when its answer is at least
    /// `age_ms` old at `now_ms` and no question for it is out.
    pub fn again(&mut self, key: &Key, now_ms: u64, age_ms: u64) {
        if let Some(row) = self.rows.get_mut(key)
            && !row.out
            && row.asked_ms.is_some_and(|at| now_ms >= at.saturating_add(age_ms))
        {
            row.asked_ms = None;
        }
    }

    /// Questions that never got an answer may go out again.
    pub fn lost(&mut self, keys: &[Key]) {
        for key in keys {
            if let Some(row) = self.rows.get_mut(key) {
                row.out = false;
            }
        }
    }

    /// An answer; `true` when what is known of the row changed.
    pub fn answer(&mut self, key: &Key, reply: ValueReply) -> bool {
        let Some(row) = self.rows.get_mut(key) else { return false };
        row.out = false;
        row.later = match reply {
            ValueReply::Later => row.later.saturating_add(1),
            _ => 0,
        };
        let known = match reply {
            ValueReply::Value(value) => Known::Value(value),
            ValueReply::Unresolved => Known::Unresolved,
            ValueReply::Later if row.later < LATER_TRIES => return false,
            // Five times "not yet" ends like an error of the source.
            ValueReply::Failed | ValueReply::Later => match &row.known {
                Some(_) => return false,
                None => Known::Unresolved,
            },
        };
        row.known.replace(known.clone()) != Some(known)
    }
}

//! One row per placeholder and player, or per placeholder for everyone: what
//! is known of it, when it was asked and how many watched texts use it. Rows
//! survive a commit; a row nobody uses goes at the end of the next commit, and
//! the rows of a player go when the player leaves. Rows that wait for their
//! next question stand in a queue by the time it is due, so a look for the
//! questions due sees only those.

use std::collections::{BTreeMap, BTreeSet};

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
    /// How often it is asked again, by the settings of the running configuration.
    interval_ms: u64,
    /// When its next question is due, while it stands in the queue.
    due_ms: Option<u64>,
}

impl Row {
    /// When the next question is due; `None` while nobody uses the row or a
    /// question for it is out.
    fn next_ms(&self) -> Option<u64> {
        let wait = match self.later {
            0 => self.interval_ms,
            n if n < LATER_TRIES => LATER_MS,
            _ => self.interval_ms.max(LATER_REST_MS),
        };
        (self.uses > 0 && !self.out).then(|| self.asked_ms.map_or(0, |at| at.saturating_add(wait)))
    }
}

#[derive(Debug, Default)]
pub struct Table {
    rows: BTreeMap<Key, Row>,
    /// Rows some text uses and no question for is out, by when they are due.
    queue: BTreeSet<(u64, Key)>,
}

impl Table {
    /// A watched text uses the row of `key`, asked again every `interval_ms`.
    pub fn take(&mut self, key: Key, placeholder: &Placeholder, quiet: bool, interval_ms: u64) {
        let row = self.rows.entry(key.clone()).or_insert_with(|| Row {
            placeholder: placeholder.clone(),
            known: None,
            asked_ms: None,
            out: false,
            uses: 0,
            loud: 0,
            later: 0,
            interval_ms,
            due_ms: None,
        });
        row.uses += 1;
        row.loud += u32::from(!quiet);
        self.queue_again(&key);
    }

    /// A watched text no longer uses it.
    pub fn give_back(&mut self, key: &Key, quiet: bool) {
        if let Some(row) = self.rows.get_mut(key) {
            row.uses = row.uses.saturating_sub(1);
            row.loud = row.loud.saturating_sub(u32::from(!quiet));
        }
        self.queue_again(key);
    }

    /// The row of `key` takes its place in the queue anew, after a change.
    fn queue_again(&mut self, key: &Key) {
        let Some(row) = self.rows.get_mut(key) else { return };
        let next = row.next_ms();
        if next == row.due_ms {
            return;
        }
        if let Some(at) = std::mem::replace(&mut row.due_ms, next) {
            self.queue.remove(&(at, key.clone()));
        }
        if let Some(at) = next {
            self.queue.insert((at, key.clone()));
        }
    }

    /// New settings: every row takes its interval from `interval_ms`.
    pub fn retune(&mut self, interval_ms: impl Fn(&Placeholder) -> u64) {
        let keys: Vec<Key> = self.rows.keys().cloned().collect();
        for key in keys {
            if let Some(row) = self.rows.get_mut(&key) {
                row.interval_ms = interval_ms(&row.placeholder);
            }
            self.queue_again(&key);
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
        let gone: Vec<Key> = self.rows.keys().filter(|key| key.player == Some(player)).cloned().collect();
        for key in gone {
            if let Some(at) = self.rows.remove(&key).and_then(|row| row.due_ms) {
                self.queue.remove(&(at, key));
            }
        }
    }

    pub fn placeholder(&self, key: &Key) -> Option<&Placeholder> {
        self.rows.get(key).map(|row| &row.placeholder)
    }

    pub fn known(&self, key: &Key) -> Option<&Known> {
        self.rows.get(key)?.known.as_ref()
    }

    /// Rows some text uses whose time has come and that are not asked now,
    /// at most `limit` of them, the longest due first, with the time each was
    /// asked last.
    pub fn due(&self, now_ms: u64, limit: usize) -> Vec<(Key, Placeholder, Option<u64>)> {
        let due = self.queue.iter().take_while(|(at, _)| *at <= now_ms).take(limit);
        let row = |key: &Key| self.rows.get(key).map(|row| (key.clone(), row.placeholder.clone(), row.asked_ms));
        due.filter_map(|(_, key)| row(key)).collect()
    }

    /// The rows of `keys` are asked at `now_ms`.
    pub fn ask(&mut self, keys: &[Key], now_ms: u64) {
        for key in keys {
            if let Some(row) = self.rows.get_mut(key) {
                row.asked_ms = Some(now_ms);
                row.out = true;
            }
            self.queue_again(key);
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
        self.queue_again(key);
    }

    /// Questions that never got an answer may go out again.
    pub fn lost(&mut self, keys: &[Key]) {
        for key in keys {
            if let Some(row) = self.rows.get_mut(key) {
                row.out = false;
            }
            self.queue_again(key);
        }
    }

    /// An answer; `true` when what is known of the row changed.
    pub fn answer(&mut self, key: &Key, reply: ValueReply) -> bool {
        let changed = self.known_after(key, reply);
        self.queue_again(key);
        changed
    }

    fn known_after(&mut self, key: &Key, reply: ValueReply) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn key(written: &str) -> Key {
        Key { written: written.into(), player: None }
    }

    fn placeholder(name: &str) -> Placeholder {
        Placeholder { name: name.into(), arg: None, context: None }
    }

    fn due(table: &Table, now_ms: u64) -> Vec<String> {
        table.due(now_ms, 10).into_iter().map(|(key, _, _)| key.written).collect()
    }

    #[test]
    fn rows_wait_in_a_queue_by_when_they_are_due() {
        let mut table = Table::default();
        table.take(key("%a_b%"), &placeholder("a_b"), false, 1_000);
        table.take(key("%c_d%"), &placeholder("c_d"), false, 5_000);
        assert_eq!(due(&table, 0), ["%a_b%", "%c_d%"]);
        table.ask(&[key("%a_b%"), key("%c_d%")], 0);
        assert_eq!(due(&table, 4_999), Vec::<String>::new(), "both out");
        table.answer(&key("%a_b%"), ValueReply::Value("1".into()));
        table.answer(&key("%c_d%"), ValueReply::Later);
        assert_eq!(due(&table, 999), Vec::<String>::new());
        assert_eq!(due(&table, 1_000), ["%a_b%", "%c_d%"], "not yet: again after 1 s");
        // A row nobody uses leaves the queue; new settings move the others.
        table.give_back(&key("%c_d%"), false);
        table.retune(|_| 3_000);
        assert_eq!(due(&table, 2_999), Vec::<String>::new());
        assert_eq!(due(&table, 3_000), ["%a_b%"]);
        assert_eq!(table.queue.len(), 1);
    }
}

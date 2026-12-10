//! Differences between what a client should hold and its mirror, as
//! operations. Each function leaves the mirror as the operations leave the
//! client, so the same state twice gives nothing the second time.

use std::collections::BTreeSet;

use super::mirror::{Mirror, Scoreboard, digest};
use super::op::Op;
use crate::api::{PlayerId, Text};

/// Lines a scoreboard shows at most.
pub const MAX_LINES: usize = 15;

fn index(i: usize) -> u8 {
    u8::try_from(i).unwrap_or(u8::MAX)
}

/// Header and footer; `None` hides them with empty texts.
pub fn header(viewer: PlayerId, wanted: Option<(&Text, &Text)>, mirror: &mut Mirror, out: &mut Vec<Op>) {
    let now = wanted.map(|(header, footer)| digest(&[header, footer]));
    if now == mirror.header {
        return;
    }
    let (header, footer) = match wanted {
        Some((header, footer)) => (header.clone(), footer.clone()),
        None => {
            let Ok(empty) = Text::new("") else { return };
            (empty.clone(), empty)
        }
    };
    out.push(Op::HeaderFooter { viewer, header, footer });
    mirror.header = now;
}

/// The scoreboard: the objective once, then only the title and the lines that
/// changed; a changed text keeps its line (T1). A scoreboard without lines
/// is none.
pub fn scoreboard(viewer: PlayerId, wanted: Option<(&Text, &[Text])>, mirror: &mut Mirror, out: &mut Vec<Op>) {
    let Some((title, lines)) = wanted.filter(|(_, lines)| !lines.is_empty()) else {
        if let Some(open) = mirror.scoreboard.take() {
            out.push(Op::ScoreboardClose { viewer, objective: open.objective, lines: index(open.lines.len()) });
        }
        return;
    };
    let lines = lines.get(..MAX_LINES).unwrap_or(lines);
    let objective = mirror.objective();
    let open = match &mut mirror.scoreboard {
        Some(open) => open,
        None => {
            out.push(Op::ScoreboardOpen { viewer, objective: objective.clone(), title: title.clone() });
            let title = digest(&[title]);
            mirror.scoreboard.insert(Scoreboard { objective, title, lines: Vec::new(), skipped: BTreeSet::new() })
        }
    };
    if open.title != digest(&[title]) {
        out.push(Op::ScoreboardTitle { viewer, objective: open.objective.clone(), title: title.clone() });
        open.title = digest(&[title]);
    }
    for (i, text) in lines.iter().enumerate() {
        let now = digest(&[text]);
        let had = open.lines.get(i).copied();
        if had == Some(now) {
            continue;
        }
        let (objective, line) = (open.objective.clone(), index(i));
        out.push(Op::ScoreboardLine { viewer, objective, line, text: text.clone(), new: had.is_none() });
        // Its entry joins again; the driver says when it is left out again.
        open.skipped.remove(&line);
        match open.lines.get_mut(i) {
            Some(old) => *old = now,
            None => open.lines.push(now),
        }
    }
    if open.lines.len() > lines.len() {
        let (keep, had) = (index(lines.len()), index(open.lines.len()));
        out.push(Op::ScoreboardResize { viewer, objective: open.objective.clone(), keep, had });
        open.lines.truncate(lines.len());
        open.skipped.retain(|n| *n < keep);
    }
}

/// A client shows the action bar for 3 s and fades it after 2 s (60 and 40
/// ticks): the same text goes again this long after it went last.
pub const ACTION_BAR_AGAIN_MS: u64 = 1_500;

/// The action bar: a new text at once, the same one again once
/// [`ACTION_BAR_AGAIN_MS`] passed. An empty text is none, and nothing is sent
/// when it ends: the client lets it fade.
pub fn action_bar(viewer: PlayerId, wanted: Option<&Text>, now_ms: u64, mirror: &mut Mirror, out: &mut Vec<Op>) {
    let wanted = wanted.filter(|text| !text.markup().is_empty());
    let now = wanted.map(|text| digest(&[text]));
    let due = now_ms >= mirror.action_bar_ms.saturating_add(ACTION_BAR_AGAIN_MS);
    if now == mirror.action_bar && !due {
        return;
    }
    if let Some(text) = wanted {
        out.push(Op::ActionBar { viewer, text: text.clone() });
        mirror.action_bar_ms = now_ms;
    }
    mirror.action_bar = now;
}

/// The name of the entry of `target` in the player list of its world.
pub fn tab_name(target: PlayerId, wanted: Option<&Text>, mirror: &mut Mirror, out: &mut Vec<Op>) {
    let now = wanted.map(|text| digest(&[text]));
    if now == mirror.tab_name {
        return;
    }
    out.push(Op::TabName { target, name: wanted.cloned() });
    mirror.tab_name = now;
}

/// The order of the entry of `target`; without one it goes back to 0.
pub fn tab_order(target: PlayerId, wanted: Option<i32>, mirror: &mut Mirror, out: &mut Vec<Op>) {
    if wanted == mirror.tab_order {
        return;
    }
    out.push(Op::TabOrder { target, order: wanted.unwrap_or(0) });
    mirror.tab_order = wanted;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{PlayerId, Text};

    fn v() -> PlayerId {
        PlayerId::new(0, 1)
    }

    fn t(s: &str) -> Text {
        Text::new(s).expect("a text")
    }

    fn lines(texts: &[&str]) -> Vec<Text> {
        texts.iter().map(|s| t(s)).collect()
    }

    #[test]
    fn same_state_gives_no_operations() {
        let mut mirror = Mirror::default();
        let (h, f, title) = (t("<gold>Head"), t("Foot"), t("Title"));
        let side = lines(&["one", "two"]);
        let mut first = Vec::new();
        header(v(), Some((&h, &f)), &mut mirror, &mut first);
        scoreboard(v(), Some((&title, &side)), &mut mirror, &mut first);
        assert_eq!(first.len(), 4, "{first:?}");
        let mut again = Vec::new();
        header(v(), Some((&h, &f)), &mut mirror, &mut again);
        scoreboard(v(), Some((&title, &side)), &mut mirror, &mut again);
        assert_eq!(again, []);
    }

    #[test]
    fn one_changed_line_is_one_operation() {
        let mut mirror = Mirror::default();
        let title = t("Title");
        scoreboard(v(), Some((&title, &lines(&["a", "b", "c"]))), &mut mirror, &mut Vec::new());
        let mut out = Vec::new();
        scoreboard(v(), Some((&title, &lines(&["a", "B", "c"]))), &mut mirror, &mut out);
        let objective = mirror.objective();
        assert_eq!(out, [Op::ScoreboardLine { viewer: v(), objective, line: 1, text: t("B"), new: false }]);
    }

    #[test]
    fn scoreboard_is_opened_once_per_session() {
        let mut mirror = Mirror::default();
        let mut out = Vec::new();
        for (title, rows) in [("A", vec!["1"]), ("B", vec!["1", "2"]), ("B", vec!["3"])] {
            scoreboard(v(), Some((&t(title), &lines(&rows))), &mut mirror, &mut out);
        }
        let opens = out.iter().filter(|op| matches!(op, Op::ScoreboardOpen { .. })).count();
        assert_eq!(opens, 1, "{out:?}");
        assert!(out.contains(&Op::ScoreboardTitle { viewer: v(), objective: "tb_sb".into(), title: t("B") }));
        assert!(out.contains(&Op::ScoreboardResize { viewer: v(), objective: "tb_sb".into(), keep: 1, had: 2 }));
        // A new session has an empty client.
        let mut next = Mirror::default();
        out.clear();
        scoreboard(v(), Some((&t("B"), &lines(&["3"]))), &mut next, &mut out);
        assert!(matches!(out.first(), Some(Op::ScoreboardOpen { .. })), "{out:?}");
    }
}

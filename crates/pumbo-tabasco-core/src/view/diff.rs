//! Differences between what a client should hold and its mirror, as
//! operations. Each function leaves the mirror as the operations leave the
//! client, so the same state twice gives nothing the second time.

use super::mirror::{Mirror, ShownBar, Sidebar, digest};
use super::op::Op;
use crate::api::{Bar, PlayerId, Text};

/// Lines a sidebar shows at most.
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

/// The sidebar: the objective once, then only the title and the lines that
/// changed; a changed text keeps its line (T1).
pub fn sidebar(viewer: PlayerId, wanted: Option<(&Text, &[Text])>, mirror: &mut Mirror, out: &mut Vec<Op>) {
    let Some((title, lines)) = wanted else {
        if let Some(open) = mirror.sidebar.take() {
            out.push(Op::SidebarClose { viewer, objective: open.objective, lines: index(open.lines.len()) });
        }
        return;
    };
    let lines = lines.get(..MAX_LINES).unwrap_or(lines);
    let objective = mirror.objective();
    let open = match &mut mirror.sidebar {
        Some(open) => open,
        None => {
            out.push(Op::SidebarOpen { viewer, objective: objective.clone(), title: title.clone() });
            mirror.sidebar.insert(Sidebar { objective, title: digest(&[title]), lines: Vec::new() })
        }
    };
    if open.title != digest(&[title]) {
        out.push(Op::SidebarTitle { viewer, objective: open.objective.clone(), title: title.clone() });
        open.title = digest(&[title]);
    }
    for (i, text) in lines.iter().enumerate() {
        let now = digest(&[text]);
        let had = open.lines.get(i).copied();
        if had == Some(now) {
            continue;
        }
        let (objective, line) = (open.objective.clone(), index(i));
        out.push(Op::SidebarLine { viewer, objective, line, text: text.clone(), new: had.is_none() });
        match open.lines.get_mut(i) {
            Some(old) => *old = now,
            None => open.lines.push(now),
        }
    }
    if open.lines.len() > lines.len() {
        let (keep, had) = (index(lines.len()), index(open.lines.len()));
        out.push(Op::SidebarResize { viewer, objective: open.objective.clone(), keep, had });
        open.lines.truncate(lines.len());
    }
}

/// Boss bars, `wanted` in the order of the config. The client stacks bars in
/// the order they came, so a bar that comes between others hides the ones
/// after it and shows them again behind it; a bar is set only after it was
/// shown.
pub fn bars(viewer: PlayerId, wanted: &[(u8, &Bar)], mirror: &mut Mirror, out: &mut Vec<Op>) {
    mirror.bars.retain(|shown| {
        let keep = wanted.iter().any(|(index, _)| *index == shown.index);
        if !keep {
            out.push(Op::BarHide { viewer, index: shown.index });
        }
        keep
    });
    let same = mirror.bars.iter().zip(wanted).take_while(|(shown, (index, _))| shown.index == *index).count();
    for shown in mirror.bars.iter().skip(same) {
        out.push(Op::BarHide { viewer, index: shown.index });
    }
    mirror.bars.truncate(same);
    for (shown, (index, bar)) in mirror.bars.iter_mut().zip(wanted) {
        let now = ShownBar::of(*index, bar);
        if now == *shown {
            continue;
        }
        out.push(Op::BarSet {
            viewer,
            index: *index,
            title: (now.title != shown.title).then(|| bar.title.clone()),
            progress: (now.progress != shown.progress).then_some(bar.progress),
            look: (now.look != shown.look).then_some(now.look),
        });
        *shown = now;
    }
    for (index, bar) in wanted.iter().skip(same) {
        out.push(Op::BarShow { viewer, index: *index, bar: (*bar).clone() });
        mirror.bars.push(ShownBar::of(*index, bar));
    }
}

impl ShownBar {
    fn of(index: u8, bar: &Bar) -> ShownBar {
        ShownBar { index, title: digest(&[&bar.title]), progress: bar.progress, look: (bar.color, bar.style) }
    }
}

/// The action bar; nothing is sent when it ends, the client lets it fade.
pub fn action_bar(viewer: PlayerId, wanted: Option<&Text>, mirror: &mut Mirror, out: &mut Vec<Op>) {
    let now = wanted.map(|text| digest(&[text]));
    if now == mirror.action_bar {
        return;
    }
    if let Some(text) = wanted {
        out.push(Op::ActionBar { viewer, text: text.clone() });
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
    use crate::api::{Bar, BarColor, BarStyle, PlayerId, Text};

    fn v() -> PlayerId {
        PlayerId::new(0, 1)
    }

    fn t(s: &str) -> Text {
        Text::new(s).expect("a text")
    }

    fn bar(title: &str, progress: f32) -> Bar {
        Bar { title: t(title), progress, color: BarColor::Red, style: BarStyle::Solid }
    }

    fn lines(texts: &[&str]) -> Vec<Text> {
        texts.iter().map(|s| t(s)).collect()
    }

    #[test]
    fn same_state_gives_no_operations() {
        let mut mirror = Mirror::default();
        let (h, f, title, a) = (t("<gold>Head"), t("Foot"), t("Title"), t("Bar"));
        let side = lines(&["one", "two"]);
        let b = bar("Boss", 0.5);
        let mut first = Vec::new();
        header(v(), Some((&h, &f)), &mut mirror, &mut first);
        sidebar(v(), Some((&title, &side)), &mut mirror, &mut first);
        bars(v(), &[(0, &b)], &mut mirror, &mut first);
        action_bar(v(), Some(&a), &mut mirror, &mut first);
        assert_eq!(first.len(), 6, "{first:?}");
        let mut again = Vec::new();
        header(v(), Some((&h, &f)), &mut mirror, &mut again);
        sidebar(v(), Some((&title, &side)), &mut mirror, &mut again);
        bars(v(), &[(0, &b)], &mut mirror, &mut again);
        action_bar(v(), Some(&a), &mut mirror, &mut again);
        assert_eq!(again, []);
    }

    #[test]
    fn one_changed_line_is_one_operation() {
        let mut mirror = Mirror::default();
        let title = t("Title");
        sidebar(v(), Some((&title, &lines(&["a", "b", "c"]))), &mut mirror, &mut Vec::new());
        let mut out = Vec::new();
        sidebar(v(), Some((&title, &lines(&["a", "B", "c"]))), &mut mirror, &mut out);
        let objective = mirror.objective();
        assert_eq!(out, [Op::SidebarLine { viewer: v(), objective, line: 1, text: t("B"), new: false }]);
    }

    #[test]
    fn bar_is_set_only_after_it_is_shown() {
        let mut mirror = Mirror::default();
        let mut out = Vec::new();
        bars(v(), &[(0, &bar("Boss", 0.0))], &mut mirror, &mut out);
        assert_eq!(out, [Op::BarShow { viewer: v(), index: 0, bar: bar("Boss", 0.0) }]);
        out.clear();
        bars(v(), &[(0, &bar("Boss", 0.75))], &mut mirror, &mut out);
        assert_eq!(out, [Op::BarSet { viewer: v(), index: 0, title: None, progress: Some(0.75), look: None }]);
        out.clear();
        bars(v(), &[], &mut mirror, &mut out);
        bars(v(), &[(0, &bar("Boss", 0.75))], &mut mirror, &mut out);
        assert_eq!(
            out,
            [Op::BarHide { viewer: v(), index: 0 }, Op::BarShow { viewer: v(), index: 0, bar: bar("Boss", 0.75) }]
        );
    }

    #[test]
    fn changed_bar_set_is_shown_in_config_order() {
        let mut mirror = Mirror::default();
        let (a, b, c) = (bar("A", 0.1), bar("B", 0.2), bar("C", 0.3));
        bars(v(), &[(0, &a), (2, &c)], &mut mirror, &mut Vec::new());
        // The client stacks bars in the order they came: C goes and comes back after B.
        let mut out = Vec::new();
        bars(v(), &[(0, &a), (1, &b), (2, &c)], &mut mirror, &mut out);
        assert_eq!(
            out,
            [
                Op::BarHide { viewer: v(), index: 2 },
                Op::BarShow { viewer: v(), index: 1, bar: b.clone() },
                Op::BarShow { viewer: v(), index: 2, bar: c.clone() },
            ]
        );
        // A bar that goes leaves the order of the rest as it is.
        out.clear();
        bars(v(), &[(0, &a), (2, &c)], &mut mirror, &mut out);
        assert_eq!(out, [Op::BarHide { viewer: v(), index: 1 }]);
    }

    #[test]
    fn sidebar_is_opened_once_per_session() {
        let mut mirror = Mirror::default();
        let mut out = Vec::new();
        for (title, rows) in [("A", vec!["1"]), ("B", vec!["1", "2"]), ("B", vec!["3"])] {
            sidebar(v(), Some((&t(title), &lines(&rows))), &mut mirror, &mut out);
        }
        let opens = out.iter().filter(|op| matches!(op, Op::SidebarOpen { .. })).count();
        assert_eq!(opens, 1, "{out:?}");
        assert!(out.contains(&Op::SidebarTitle { viewer: v(), objective: "tb_sb".into(), title: t("B") }));
        assert!(out.contains(&Op::SidebarResize { viewer: v(), objective: "tb_sb".into(), keep: 1, had: 2 }));
        // A new session has an empty client.
        let mut next = Mirror::default();
        out.clear();
        sidebar(v(), Some((&t("B"), &lines(&["3"]))), &mut next, &mut out);
        assert!(matches!(out.first(), Some(Op::SidebarOpen { .. })), "{out:?}");
    }
}

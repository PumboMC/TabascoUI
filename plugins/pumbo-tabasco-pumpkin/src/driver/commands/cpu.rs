//! `/ui cpu`: where the time of the plugin goes and what waits, class by
//! class (`ARCHITEKTURA` §3.7, §5.2).

use std::cell::RefCell;
use std::time::Duration;

use pumbo_common::command::Sub;
use pumbo_common::lang::Lang;
use pumbo_common::rich::{Line, Segment, Text};
use pumbo_common::style;
use pumbo_common::text::{Args, Style};
use pumbo_common::ui::{self, column};
use pumbo_tabasco_core::engine::{Backlog, Core};
use pumbo_tabasco_core::view::audience::Item;

use super::{Run, look};
use crate::driver::host::Host;
use crate::driver::state::{State, with};

pub fn sub() -> Sub<Run> {
    Sub::new("cpu", "cpu", Run::Cpu).description("cpu-description").details("cpu-details")
}

/// The oldest render waits this long: animations do not keep up.
const BEHIND_MS: u64 = 250;

/// The squares of a meter of the parts.
const CELLS: u32 = 12;

/// Where the second column of the parts and of what waits starts, after the tag.
const VALUES_AT: u32 = 92;

/// The parts of a run, in the order of `Stats::phases`.
const PARTS: [&str; 4] = ["cpu-part-core", "cpu-part-values", "cpu-part-calls", "cpu-part-checks"];

/// A time for people, from microseconds.
fn took(us: u64) -> String {
    match us {
        0..1_000 => format!("{us} µs"),
        1_000..1_000_000 => format!("{:.1} ms", us as f64 / 1e3),
        _ => format!("{:.1} s", us as f64 / 1e6),
    }
}

/// What a mark brings up to date, and for whom.
fn object(lang: &Lang, core: &Core, item: &Item) -> String {
    let nick = |id| core.roster().get(id).map_or_else(|| "?".to_string(), |p| p.name.clone());
    match item {
        Item::Header(viewer) => lang.fmt("cpu-header", &[&nick(*viewer)]),
        Item::Scoreboard(viewer) => lang.fmt("cpu-scoreboard", &[&nick(*viewer)]),
        Item::ActionBar(viewer) => lang.fmt("cpu-actionbar", &[&nick(*viewer)]),
        Item::TabName(target) => lang.fmt("cpu-tab-name", &[&nick(*target)]),
        Item::TabOrder(target) => lang.fmt("cpu-tab-order", &[&nick(*target)]),
        Item::Team(viewer, team) => lang.fmt("cpu-team", &[core.team(*team).unwrap_or("?"), &nick(*viewer)]),
    }
}

/// The row of one class: its name, and what waits in it; the hover names
/// what waits longest.
fn class_row(lang: &Lang, core: &Core, backlog: Backlog) -> (String, Line) {
    let name = lang.get(&format!("cpu-class-{}", backlog.class));
    let count = style::number(lang, u64::try_from(backlog.count).unwrap_or(u64::MAX));
    let value = match backlog.oldest {
        Some((item, age_ms)) => {
            let age = took(age_ms.saturating_mul(1_000));
            let oldest = Text::parse_with(&object(lang, core, &item), Style::colored(style::VALUE));
            Segment::colored(lang.fmt("cpu-oldest", &[&count, &age]), style::VALUE).on_hover(oldest)
        }
        None => Segment::colored(count, style::VALUE),
    };
    (name, Line::from(value))
}

/// Rows of two columns under a heading: the second starts at one pixel in
/// every row.
fn table(ui: &ui::Ui, rows: Vec<(String, Line)>) -> Vec<Line> {
    let cells = rows
        .into_iter()
        .map(|(label, value)| vec![Line::from(Segment::colored(format!("    {label}"), style::VALUE)), value])
        .collect();
    ui.table(&[column(VALUES_AT, 4)], None, cells)
}

pub fn reply(lang: &Lang, state: &RefCell<State>, host: &mut impl Host) -> Text {
    let now = host.now_us();
    let got = with(state, host, |s| {
        let classes: Vec<(String, Line)> =
            s.core.backlog(now / 1_000).into_iter().map(|b| class_row(lang, &s.core, b)).collect();
        (s.stats.clone(), s.core.render_count(), s.core.frames(now / 1_000), classes)
    });
    let Some((stats, renders, frames, classes)) = got else {
        return style::error(lang, "command-error", &Args::new());
    };
    let ui = look::ui();
    let running = Duration::from_micros(stats.since_us.map_or(0, |since| now.saturating_sub(since)));
    let title = lang.format("cpu-title", &Args::new().arg(style::value(style::duration(lang, running))));
    let field = |key: &str, value: String| ui.field_value(&lang.get(key), &value);
    let total: u64 = stats.phases.iter().sum();
    let runs = style::number(lang, stats.runs);
    let mut rows = vec![
        field("cpu-work", lang.fmt("cpu-work-value", &[&took(total), &runs, &took(stats.longest_us)])),
        field("cpu-renders", style::number(lang, renders)),
    ];
    if frames.asked > 0 {
        let (shown, asked) = (style::number(lang, frames.asked - frames.dropped), style::number(lang, frames.asked));
        rows.push(field("cpu-animations", lang.fmt("cpu-animations-value", &[&shown, &asked])));
        if frames.oldest_ms >= BEHIND_MS {
            let waiting = style::number(lang, u64::try_from(frames.waiting).unwrap_or(u64::MAX));
            let behind = lang.fmt("cpu-behind", &[&waiting, &took(frames.oldest_ms.saturating_mul(1_000))]);
            rows.push(ui.text_row(Line::parse_with(&behind, Style::colored(style::WARN))));
        }
    }
    rows.push(field("cpu-operations", style::number(lang, stats.ops)));
    // The share of each part as a meter in the flame: the hottest is the longest.
    rows.push(ui.section(&lang.get("cpu-parts"), None));
    let flame = look::flame(CELLS as usize);
    let parts = PARTS.iter().zip(stats.phases).map(|(key, us)| {
        let percent = (us * 100 + total / 2).checked_div(total).unwrap_or(0);
        let meter = ui::meter(&flame, us, total, CELLS)
            .with(Segment::colored(format!(" {percent}%"), style::VALUE))
            .on_hover(Text::parse_with(&took(us), Style::colored(style::VALUE)));
        (lang.get(key), meter)
    });
    rows.extend(table(&ui, parts.collect()));
    rows.push(ui.section(&lang.get("cpu-waiting"), None));
    rows.extend(table(&ui, classes));
    ui.panel(Line::parse_with(&title, Style::colored(ui.palette.light)), rows, Line::new())
}

#[cfg(test)]
mod tests {
    use pumbo_common::rich::{Line, Text};

    use crate::driver::commands::{self, Sender};
    use crate::testing::scenario::Stack;

    /// `/ui cpu` from the console, as text.
    fn cpu(stack: &mut Stack) -> String {
        let lang = crate::driver::lang("en");
        let allowed = |_: &str| true;
        let dir = std::env::temp_dir();
        let sender = Sender { lang: &lang, console: true, allowed: &allowed, dir: &dir, player: None };
        commands::run(&["cpu".to_string()], &sender, &stack.state, &mut stack.host).plain()
    }

    /// `/ui cpu` of a player with every node: the panel with its hovers.
    fn cpu_text(stack: &mut Stack) -> Text {
        let lang = crate::driver::lang("en");
        let allowed = |_: &str| true;
        let dir = std::env::temp_dir();
        let player = Some(crate::testing::FakeHost::uuid_of("Alfa"));
        let sender = Sender { lang: &lang, console: false, allowed: &allowed, dir: &dir, player };
        commands::run(&["cpu".to_string()], &sender, &stack.state, &mut stack.host)
    }

    /// `ms` later the core takes in what the handlers queued, without time to send anything.
    fn later(stack: &mut Stack, ms: u64) {
        stack.host.now_us += ms * 1_000;
        let now_ms = stack.host.now_us / 1_000;
        let mut state = stack.state.borrow_mut();
        while let Some(event) = state.queue.pop_front() {
            state.core.event(event);
        }
        state.core.step(now_ms, 0, true);
    }

    #[test]
    fn cpu_says_when_animations_fall_behind() {
        use pumbo_tabasco_core::api::config::Candidate;

        let mut stack = Stack::shipped();
        let tablist = "header = [\"%animation:wave% %player_ping%\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n";
        let wave = "[wave]\ninterval-ms = 100\nframes = [\"A\", \"B\"]\n";
        let files = [("tablist.toml", tablist), ("animations.toml", wave)].map(|(f, t)| (f.to_string(), t.to_string()));
        stack.state.borrow_mut().core.commit(Candidate::from_texts(files)).expect("configured");
        stack.host.join("Alfa");
        stack.host.join("Beta");
        stack.calm();
        let line = |reply: &str| reply.lines().find(|l| l.contains("Animations")).unwrap_or_default().to_string();
        assert!(line(&cpu(&mut stack)).ends_with(" frames shown"), "{}", cpu(&mut stack));
        // From now on nothing gets the time to render: every frame waits for the one before.
        stack.state.borrow_mut().running = true;
        for _ in 0..10 {
            later(&mut stack, 100);
        }
        let reply = cpu(&mut stack);
        let behind = reply.lines().find(|l| l.contains("Frames drop")).unwrap_or_default();
        assert!(behind.contains("! Frames drop: 2 renders wait, the oldest "), "{reply}");
        let line = line(&reply);
        let numbers: Vec<u64> = line.split(' ').filter_map(|w| w.replace(',', "").parse().ok()).collect();
        assert!(numbers.first() < numbers.get(1), "fewer frames shown than asked: {reply}");
    }

    #[test]
    fn cpu_names_the_oldest_dirty_object_of_each_class() {
        let mut stack = Stack::new();
        stack.host.join("Alfa");
        stack.host.join("Beta");
        stack.calm();
        // From now on the handlers only queue, and nothing gets sent.
        stack.state.borrow_mut().running = true;
        stack.host.join("Gamma");
        later(&mut stack, 0);
        stack.host.join("Delta");
        later(&mut stack, 2_000);
        stack.host.now_us += 3_000_000;
        let reply = cpu_text(&mut stack);
        // The row of a class, and its hover: what waits longest.
        let line = |class: &str| {
            let line = reply.lines.iter().find(|l| l.plain().contains(class));
            let hover = line.and_then(|l| l.segments.iter().find_map(|s| s.hover.as_ref())).map(Text::plain);
            format!("{}: {}", line.map(Line::plain).unwrap_or_default(), hover.unwrap_or_default())
        };
        // In each class the object that waits longest comes from the join of Gamma, 5 s ago.
        let first = line("first images");
        let reply = reply.plain();
        assert!(first.contains("the oldest 5.0 s") && first.ends_with("Gamma"), "{reply}");
        assert!(line("own screen").ends_with("4, the oldest 5.0 s: header for Alfa"), "{reply}");
        assert!(line("player list").ends_with("2, the oldest 5.0 s: TAB order of Gamma"), "{reply}");
        assert!(line("name tags").ends_with("4, the oldest 5.0 s: team tb_ngamma for Alfa"), "{reply}");
    }
}

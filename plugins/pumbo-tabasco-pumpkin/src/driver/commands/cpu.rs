//! `/ui cpu`: where the time of the plugin goes and what waits, class by
//! class (`ARCHITEKTURA` §3.7, §5.2).

use std::cell::RefCell;
use std::time::Duration;

use pumbo_common::command::Sub;
use pumbo_common::lang::Lang;
use pumbo_common::rich::{Line, Segment, Text};
use pumbo_common::style;
use pumbo_common::text::Args;
use pumbo_tabasco_core::engine::{Backlog, Core};
use pumbo_tabasco_core::view::audience::Item;

use super::Run;
use crate::driver::host::Host;
use crate::driver::state::{State, with};

pub fn sub() -> Sub<Run> {
    Sub::new("cpu", "cpu", Run::Cpu).description("cpu-description").details("cpu-details")
}

/// The oldest render waits this long: animations do not keep up.
const BEHIND_MS: u64 = 250;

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

/// The row of one class: its name, and what waits in it.
fn class_row(lang: &Lang, core: &Core, backlog: Backlog) -> (String, String) {
    let name = lang.get(&format!("cpu-class-{}", backlog.class));
    let label = lang.fmt("cpu-class", &[&backlog.class.to_string(), &name]);
    let count = style::number(lang, u64::try_from(backlog.count).unwrap_or(u64::MAX));
    let value = match backlog.oldest {
        Some((item, age_ms)) => {
            let age = took(age_ms.saturating_mul(1_000));
            lang.fmt("cpu-oldest", &[&count, &age, &object(lang, core, &item)])
        }
        None => lang.fmt("cpu-waiting", &[&count]),
    };
    (label, value)
}

pub fn reply(lang: &Lang, state: &RefCell<State>, host: &mut impl Host) -> Text {
    let now = host.now_us();
    let got = with(state, host, |s| {
        let classes: Vec<(String, String)> =
            s.core.backlog(now / 1_000).into_iter().map(|b| class_row(lang, &s.core, b)).collect();
        (s.stats.clone(), s.core.render_count(), s.core.frames(now / 1_000), classes)
    });
    let Some((stats, renders, frames, classes)) = got else {
        return style::error(lang, "command-error", &Args::new());
    };
    let running = Duration::from_micros(stats.since_us.map_or(0, |since| now.saturating_sub(since)));
    let mut text = style::info(lang, "cpu-title", &Args::new().arg(style::duration(lang, running)));
    let mut row = |label: String, value: String| {
        let label = Segment::colored(format!("{label}: "), style::INFO);
        text.push(Line::new().with(label).with(Segment::colored(value, style::VALUE)));
    };
    let total = took(stats.phases.iter().sum());
    let runs = style::number(lang, stats.runs);
    row(lang.get("cpu-work"), lang.fmt("cpu-work-value", &[&total, &runs, &took(stats.longest_us)]));
    let parts = stats.phases.map(took);
    row(lang.get("cpu-parts"), lang.fmt("cpu-parts-value", &parts.each_ref().map(String::as_str)));
    row(lang.get("cpu-renders"), style::number(lang, renders));
    if frames.asked > 0 {
        let (shown, asked) = (frames.asked - frames.dropped, frames.asked);
        let (shown, asked) = (style::number(lang, shown), style::number(lang, asked));
        let value = if frames.oldest_ms >= BEHIND_MS {
            let waiting = style::number(lang, u64::try_from(frames.waiting).unwrap_or(u64::MAX));
            lang.fmt(
                "cpu-animations-behind",
                &[&shown, &asked, &waiting, &took(frames.oldest_ms.saturating_mul(1_000))],
            )
        } else {
            lang.fmt("cpu-animations-value", &[&shown, &asked])
        };
        row(lang.get("cpu-animations"), value);
    }
    row(lang.get("cpu-operations"), style::number(lang, stats.ops));
    for (label, value) in classes {
        row(label, value);
    }
    text
}

#[cfg(test)]
mod tests {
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
        let line = |reply: &str| reply.lines().find(|l| l.starts_with("Animations")).unwrap_or_default().to_string();
        assert!(line(&cpu(&mut stack)).ends_with(" frames shown"), "{}", cpu(&mut stack));
        // From now on nothing gets the time to render: every frame waits for the one before.
        stack.state.borrow_mut().running = true;
        for _ in 0..10 {
            later(&mut stack, 100);
        }
        let reply = cpu(&mut stack);
        let line = line(&reply);
        assert!(line.contains("they do not keep up") && line.contains("2 renders wait, the oldest for"), "{reply}");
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
        let reply = cpu(&mut stack);
        let line = |class: &str| reply.lines().find(|l| l.contains(class)).unwrap_or_default().to_string();
        // In each class the object that waits longest comes from the join of Gamma, 5 s ago.
        let first = line("Class 0");
        assert!(first.contains("the oldest for 5.0 s") && first.ends_with("Gamma"), "{reply}");
        assert!(line("Class 1").ends_with("4 waiting, the oldest for 5.0 s: header for Alfa"), "{reply}");
        assert!(line("Class 2").ends_with("2 waiting, the oldest for 5.0 s: TAB order of Gamma"), "{reply}");
        assert!(line("Class 3").ends_with("4 waiting, the oldest for 5.0 s: team tb_ngamma for Alfa"), "{reply}");
    }
}

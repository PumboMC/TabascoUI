//! `/pt parse <player> <text>`: the text the way the player sees it, with the
//! values of PumboPerms and PumpkinPIE asked once, and what nobody answered.
//! A player who asks gets the text as its own system message, so its colors,
//! font, clicks and hovers are the ones a player would get.

use std::cell::RefCell;

use pumbo_common::command::Sub;
use pumbo_common::id::Uuid;
use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::style;
use pumbo_common::text::Args;
use pumbo_tabasco_core::template::parse_command::parse_plan;

use super::{Run, online};
use crate::driver::host::Host;
use crate::driver::source;
use crate::driver::state::{State, with};

pub fn sub() -> Sub<Run> {
    Sub::new("parse", "parse", Run::Parse).usage("<player> <text>", 2).description("parse-description")
}

/// `sender` is the player who asked, `None` for the console.
pub fn reply(lang: &Lang, state: &RefCell<State>, host: &mut impl Host, sender: Option<Uuid>, args: &[String]) -> Text {
    let name = args.first().map_or("", String::as_str);
    let text = args.get(1..).unwrap_or_default().join(" ");
    let not_found = || style::error(lang, "command-player-not-found", &Args::new().arg(style::value(name)));
    let Some((uuid, nick)) = online(host, name) else { return not_found() };
    let now_ms = host.now_us() / 1_000;
    let asked = with(state, host, |s| {
        let id = s.core.roster().id_of(uuid)?;
        let keep = s.core.settings().placeholders.keep();
        Some(parse_plan(&text, id, s.core.settings()).map(|plan| {
            let questions = source::questions(s.core.roster(), &mut s.own, now_ms, plan.requests.clone());
            (plan, questions, keep, std::mem::take(&mut s.links))
        }))
    });
    let (plan, questions, keep, mut links) = match asked.flatten() {
        None => return not_found(),
        Some(Err(why)) => return style::error(lang, "parse-bad", &Args::new().arg(why)),
        Some(Ok(asked)) => asked,
    };
    let replies = source::fetch(host, &mut links, host.now_us() / 1_000, &questions);
    with(state, host, |s| s.links = links);
    let (shown, unresolved) = plan.report(&replies, keep);
    let plain = shown.as_ref().map(|t| t.plain()).unwrap_or_default();
    let mut reply = match (sender, shown) {
        (Some(to), Some(shown)) => {
            host.system_message(to, &shown);
            style::info(lang, "parse-above", &Args::new().arg(style::value(&nick)))
        }
        _ => style::info(lang, "parse-sees", &Args::new().arg(style::value(&nick)).arg(plain)),
    };
    let more = if unresolved.is_empty() {
        style::success(lang, "parse-answered", &Args::new())
    } else {
        style::warn(lang, "parse-unresolved", &Args::new().arg(unresolved.join(", ")))
    };
    reply.lines.extend(more.lines);
    reply
}

#[cfg(test)]
mod tests {
    use pumbo_tabasco_core::api::config::Candidate;
    use pumbo_text::{Color, NamedColor};

    use super::*;
    use crate::testing::FakeHost;
    use crate::testing::fake_pie::FakePie;
    use crate::testing::scenario::Stack;

    /// Alfa online with PumpkinPIE that knows her ping.
    fn alfa() -> (Stack, Uuid) {
        let mut stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        state
            .core
            .commit(Candidate::from_texts([("tablist.toml".into(), "header = []\nfooter = []\n".into())]))
            .expect("files");
        *stack.state.borrow_mut() = state;
        let mut pie = FakePie::default();
        pie.per_player.insert(("%player_ping%".into(), "Alfa".into()), "17".into());
        stack.host.pie = Some(pie);
        let alfa = stack.host.join("Alfa");
        stack.ticks(5);
        (stack, alfa)
    }

    fn parse(stack: &mut Stack, sender: Option<Uuid>, line: &str) -> String {
        let args: Vec<String> = line.split_whitespace().map(String::from).collect();
        reply(&crate::driver::lang("en"), &stack.state, &mut stack.host, sender, &args).plain()
    }

    #[test]
    fn parse_shows_the_text_a_player_would_see() {
        let (mut stack, alfa) = alfa();
        let answer = parse(&mut stack, Some(alfa), "alfa &6Ping %player_ping%");
        assert!(answer.contains("Alfa"), "{answer}");
        let line = stack.host.client(alfa).chat.last().cloned().expect("a system message");
        assert_eq!(line.plain_text(), "Ping 17");
        let gold = line.extra.iter().chain([&line]).any(|c| c.style.color == Some(Color::Named(NamedColor::Gold)));
        assert!(gold, "{line:?}");
        let console = parse(&mut stack, None, "Alfa &6Ping %player_ping%");
        assert!(console.contains("Alfa sees: Ping 17"), "{console}");
        assert_eq!(FakeHost::uuid_of("Alfa"), alfa);
    }

    #[test]
    fn parse_lists_what_nobody_answered() {
        let (mut stack, _) = alfa();
        let answer = parse(&mut stack, None, "Alfa %foo_bar% %player_ping%");
        assert!(answer.contains("Nobody answers: %foo_bar%"), "{answer}");
        assert!(!answer.contains("answers: %foo_bar%, %player_ping%"), "{answer}");
        let answer = parse(&mut stack, None, "Alfa %player_ping%");
        assert!(answer.contains("Every placeholder has an answer"), "{answer}");
    }
}

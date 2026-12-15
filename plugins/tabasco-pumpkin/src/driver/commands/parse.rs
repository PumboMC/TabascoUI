//! `/ui parse <player> <text>`: the text the way the player sees it, with the
//! values of PumboPerms and PumpkinPIE asked once, and what nobody answered.
//! A player who asks gets the text as its own system message, so its colors,
//! font, clicks and hovers are the ones a player would get.

use pumbo_common::command::Sub;
use pumbo_common::id::Uuid;
use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::style;
use pumbo_common::text::Args;
use tabasco_core::template::parse_command::parse_plan;

use super::{Run, online};
use crate::driver::host::Host;
use crate::driver::source;
use crate::driver::state::{Shared, with};

pub fn sub() -> Sub<Run> {
    Sub::new("parse", "parse", Run::Parse)
        .usage("<player> <text>", 2)
        .description("parse-description")
        .details("parse-details")
}

/// `sender` is the player who asked, `None` for the console.
pub async fn reply(lang: &Lang, state: &Shared, host: &mut impl Host, sender: Option<Uuid>, args: &[String]) -> Text {
    let name = args.first().map_or("", String::as_str);
    let text = args.get(1..).unwrap_or_default().join(" ");
    let not_found = || style::error(lang, "command-player-not-found", &Args::new().arg(style::value(name)));
    let Some((uuid, nick)) = online(host, name) else { return not_found() };
    let now_ms = host.now_us() / 1_000;
    let asked = with(state, host, |s| {
        let id = s.core.roster().id_of(uuid)?;
        let keep = s.core.settings().placeholders.keep();
        Some(parse_plan(&text, id, s.core.settings(), s.core.derived()).map(|plan| {
            let questions = source::questions(s.core.roster(), &mut s.own, now_ms, plan.requests.clone());
            (plan, questions, keep, std::mem::take(&mut s.links))
        }))
    });
    let (plan, questions, keep, mut links) = match asked.flatten() {
        None => return not_found(),
        Some(Err(why)) => return style::error(lang, "parse-bad", &Args::new().arg(why)),
        Some(Ok(asked)) => asked,
    };
    let now = host.now_us() / 1_000;
    let replies = source::fetch(host, &mut links, now, &questions).await;
    // Animations show their frame of the moment of the command.
    let reported = with(state, host, |s| {
        s.links = links;
        plan.report(&replies, keep, s.core.derived(), now_ms, &nick)
    });
    let (shown, unresolved) = reported.unwrap_or_default();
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
    use pumbo_text::{Color, NamedColor};
    use tabasco_core::api::config::Candidate;

    use super::*;
    use crate::driver::state::State;
    use crate::testing::FakeHost;
    use crate::testing::block_on;
    use crate::testing::fake_pie::FakePie;
    use crate::testing::scenario::Stack;

    /// Alfa online with PumpkinPIE that knows her ping, and the files of `more`.
    fn alfa(more: &[(&str, &str)]) -> (Stack, Uuid) {
        let mut stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        let files = more.iter().map(|(file, text)| (file.to_string(), text.to_string()));
        let files = files.chain([("tablist.toml".into(), "header = []\nfooter = []\n".into())]);
        state.core.commit(Candidate::from_texts(files)).expect("files");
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
        block_on(reply(&crate::driver::lang("en"), &stack.state, &mut stack.host, sender, &args)).plain()
    }

    #[test]
    fn parse_shows_the_text_a_player_would_see() {
        let (mut stack, alfa) = alfa(&[]);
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
        let (mut stack, _) = alfa(&[]);
        let answer = parse(&mut stack, None, "Alfa %foo_bar% %player_ping%");
        assert!(answer.contains("Nobody answers: %foo_bar%"), "{answer}");
        assert!(!answer.contains("answers: %foo_bar%, %player_ping%"), "{answer}");
        let answer = parse(&mut stack, None, "Alfa %player_ping%");
        assert!(answer.contains("Every placeholder has an answer"), "{answer}");
    }

    #[test]
    fn parse_shows_the_frame_and_the_condition() {
        let wave = "[wave]\ninterval-ms = 1000\nframes = [\"A\", \"B %player_ping%\"]\n";
        let vip = "[vip]\nconditions = [\"permission:server:vip\", \"%player_ping% < 100\"]\ntrue = \"VIP\"\nfalse = \"guest\"\n";
        let (mut stack, alfa) = alfa(&[("animations.toml", wave), ("conditions.toml", vip)]);
        if let Some(player) = stack.host.player_mut(alfa) {
            player.permissions.push("server:vip".into());
        }
        // The frame of the moment of the command, and the condition by the ping and the permission of Alfa.
        stack.host.now_us = 1_000_000;
        let answer = parse(&mut stack, None, "Alfa %animation:wave% %condition:vip%");
        assert!(answer.contains("Alfa sees: B 17 VIP"), "{answer}");
        assert!(answer.contains("Every placeholder has an answer"), "{answer}");
        if let Some(player) = stack.host.player_mut(alfa) {
            player.permissions.clear();
        }
        stack.host.now_us = 2_000_000;
        let answer = parse(&mut stack, None, "Alfa %animation:wave% %condition:vip%");
        assert!(answer.contains("Alfa sees: A guest"), "{answer}");
    }
}

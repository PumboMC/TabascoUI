//! `/ui toggle <what> [player]`: a player hides a part of his screen, or
//! shows it again (`ARCHITEKTURA` §9). The choice is kept in
//! `data/players.json` and lasts across restarts; the choice of another
//! player needs `pumbotabasco:toggle.others`.

use std::cell::RefCell;

use pumbo_common::command::Sub;
use pumbo_common::rich::Text;
use pumbo_common::style;
use pumbo_common::text::Args;
use pumbo_tabasco_core::api::Kind;

use super::{Run, Sender, online};
use crate::driver::files;
use crate::driver::host::{Host, Level};
use crate::driver::state::{State, with};

/// What a player may hide, by its name in the command.
pub const NAMES: &[(&str, Kind)] = &[("scoreboard", Kind::Scoreboard), ("actionbar", Kind::ActionBar)];

/// The node for the choice of another player.
const OTHERS: &str = "pumbotabasco:toggle.others";

pub fn sub() -> Sub<Run> {
    Sub::new("toggle", "toggle", Run::Toggle)
        .usage("<what> [player]", 1)
        .description("toggle-description")
        .details("toggle-details")
}

/// Hides or shows `args[0]` for the sender, or for the player `args[1]`, and
/// keeps the choice. The reply, and whether it is a message to the player
/// about his own screen.
pub fn reply(sender: &Sender, state: &RefCell<State>, host: &mut impl Host, args: &[String]) -> (Text, bool) {
    let lang = sender.lang;
    let error = |key: &str, args: &Args| (style::error(lang, key, args), false);
    let what = args.first().map_or("", String::as_str);
    let Some((name, kind)) = NAMES.iter().copied().find(|(name, _)| name.eq_ignore_ascii_case(what)) else {
        let names: Vec<&str> = NAMES.iter().map(|(name, _)| *name).collect();
        return error("toggle-unknown", &Args::new().arg(style::value(what)).arg(names.join(", ")));
    };
    let me = sender.player.and_then(|uuid| host.players().into_iter().find(|p| p.uuid == uuid));
    let (uuid, nick) = match (args.get(1), &me) {
        (Some(name), _) => match online(host, name) {
            Some(target) => target,
            None => return error("command-player-not-found", &Args::new().arg(style::value(name))),
        },
        (None, Some(me)) => (me.uuid, me.name.clone()),
        (None, None) => return error("toggle-console", &Args::new()),
    };
    let own = me.as_ref().is_some_and(|me| me.uuid == uuid);
    if !own && !(sender.allowed)(OTHERS) {
        return error("command-no-permission", &Args::new());
    }
    let done = with(state, host, |s| {
        let hidden = !s.core.hidden().contains(&(uuid, kind));
        s.core.hide(uuid, kind, hidden);
        (hidden, s.core.hidden())
    });
    let Some((hidden, choices)) = done else { return error("command-error", &Args::new()) };
    if let Err(e) = files::save_hidden(sender.dir, &choices, NAMES) {
        host.log(Level::Warn, &format!("PumboTabasco cannot write {}: {e}", files::PLAYERS));
    }
    let key = if hidden { "toggle-hidden" } else { "toggle-shown" };
    (style::success(lang, key, &Args::new().arg(name).arg(style::value(&nick))), own)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use crate::driver::commands::{self, Sender};
    use crate::driver::lifecycle;
    use crate::testing::FakeHost;
    use crate::testing::scenario::Stack;

    /// What a player has by default: `/ui` and his own toggle.
    const PLAYER: &[&str] = &["pumbotabasco:command", "pumbotabasco:toggle"];

    /// A data folder of its own for a test.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pumbotabasco-toggle-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// The plugin as it starts on a server without players, with the files of `dir`.
    fn started(dir: &Path) -> Stack {
        let mut stack = Stack::new();
        lifecycle::start(&stack.state, &mut stack.host, dir);
        stack
    }

    /// `/ui <words>` of the player `nick`, who has the nodes `nodes`; the reply as text.
    fn pt(stack: &mut Stack, dir: &Path, nick: &str, nodes: &[&str], words: &str) -> String {
        let lang = crate::driver::lang("en");
        let allowed = |node: &str| nodes.contains(&node);
        let player = Some(FakeHost::uuid_of(nick));
        let sender = Sender { lang: &lang, console: false, allowed: &allowed, dir, player };
        let args: Vec<String> = words.split_whitespace().map(String::from).collect();
        commands::run(&args, &sender, &stack.state, &mut stack.host).plain()
    }

    #[test]
    fn choice_survives_a_restart() {
        let dir = folder("restart");
        let mut stack = started(&dir);
        let alfa = stack.host.join("Alfa");
        let beta = stack.host.join("Beta");
        stack.calm();
        assert_eq!(stack.host.client(alfa).sidebar.as_deref(), Some("tb_sb"));
        let reply = pt(&mut stack, &dir, "Alfa", PLAYER, "toggle scoreboard");
        assert!(reply.contains("hidden"), "{reply}");
        stack.ticks(5);
        assert_eq!(stack.host.client(alfa).sidebar, None);
        // The server stops; on the next start both join again.
        stack.stop();
        let mut stack = started(&dir);
        let alfa = stack.host.join("Alfa");
        let beta_again = stack.host.join("Beta");
        assert_eq!(beta, beta_again);
        stack.calm();
        assert_eq!(stack.host.client(alfa).sidebar, None, "Alfa still hides it");
        assert_eq!(stack.host.client(beta).sidebar.as_deref(), Some("tb_sb"));
        // The same command shows it again.
        let reply = pt(&mut stack, &dir, "Alfa", PLAYER, "toggle scoreboard");
        assert!(reply.contains("shows"), "{reply}");
        stack.ticks(40);
        assert_eq!(stack.host.client(alfa).sidebar.as_deref(), Some("tb_sb"));
        let broken: Vec<String> = stack.host.clients().flat_map(|(_, c)| c.broken.clone()).collect();
        assert_eq!(broken, Vec::<String>::new());
    }

    #[test]
    fn toggle_of_another_player_needs_its_node() {
        let dir = folder("others");
        let mut stack = started(&dir);
        let alfa = stack.host.join("Alfa");
        let beta = stack.host.join("Beta");
        stack.calm();
        // Without `toggle.others` Alfa hides his own, not the one of Beta.
        let reply = pt(&mut stack, &dir, "Alfa", PLAYER, "toggle scoreboard Beta");
        stack.ticks(5);
        assert_eq!(stack.host.client(beta).sidebar.as_deref(), Some("tb_sb"), "{reply}");
        let admin = [PLAYER, &["pumbotabasco:toggle.others"]].concat();
        let reply = pt(&mut stack, &dir, "Alfa", &admin, "toggle scoreboard beta");
        assert!(reply.contains("Beta"), "{reply}");
        stack.ticks(5);
        assert_eq!(stack.host.client(beta).sidebar, None);
        assert_eq!(stack.host.client(alfa).sidebar.as_deref(), Some("tb_sb"));
        // His own name needs no other node.
        pt(&mut stack, &dir, "Alfa", PLAYER, "toggle scoreboard Alfa");
        stack.ticks(5);
        assert_eq!(stack.host.client(alfa).sidebar, None);
        // A name of nothing to hide is answered with the names there are.
        let reply = pt(&mut stack, &dir, "Alfa", PLAYER, "toggle tablist");
        assert!(reply.contains("scoreboard"), "{reply}");
    }
}

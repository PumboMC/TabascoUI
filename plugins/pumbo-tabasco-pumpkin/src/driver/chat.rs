//! A chat message, from the blocking handler of the server (`ARCHITEKTURA`
//! §5.6). The server waits for the handler, so it calls nothing that waits
//! for a client and asks no permission: the rights of the sender are in the
//! core already. The line goes to every player whose client lets chat in
//! and the event is cancelled. A message no module formats, a message
//! another Pumbo plugin holds, and an event cancelled already are left to
//! the server.

use std::cell::RefCell;
use std::collections::BTreeMap;

use pumbo_common::id::Uuid;

use super::host::{ChatMode, Host, Level};
use super::state::{State, with};
use super::{apply, chat_gates, players};

/// `message` of `sender`; true when the event is to be cancelled: the
/// players got the line from PumboTabasco.
pub fn message(
    state: &RefCell<State>,
    host: &mut impl Host,
    sender: Uuid,
    nick: &str,
    message: &str,
    cancelled: bool,
) -> bool {
    if cancelled {
        return false;
    }
    let now_ms = host.now_us() / 1_000;
    let lines = with(state, host, |s| {
        let from = s.core.roster().id_of(sender)?;
        s.core.chat(from, message, now_ms)
    });
    let Some(lines) = lines.flatten() else { return false };
    if let Some(plugin) = chat_gates::holder(host, sender) {
        host.log(Level::Debug, &format!("PumboTabasco: the chat message of {nick} is left to {plugin}"));
        return false;
    }
    let full: Vec<Uuid> =
        host.players().into_iter().filter(|p| p.chat_mode == ChatMode::Full).map(|p| p.uuid).collect();
    let calls = with(state, host, |s| {
        let ids: BTreeMap<Uuid, _> = s.core.roster().iter().map(|(id, p)| (p.uuid, id)).collect();
        let audience: Vec<_> = full.iter().filter_map(|uuid| ids.get(uuid).copied()).collect();
        players::resolve(s.core.roster(), s.core.chat_ops(&lines, &audience))
    });
    let Some(calls) = calls else { return false };
    apply::run(state, host, calls);
    host.log(Level::Info, &format!("<chat> {nick}: {message}"));
    true
}

#[cfg(test)]
mod tests {
    use pumbo_common::gate::{self, Hold};
    use pumbo_common::id::Uuid;
    use pumbo_tabasco_core::api::config::Candidate;

    use super::*;
    use crate::driver::host::{ChatMode, IpcReply, Level};
    use crate::driver::state::State;
    use crate::testing::FakeHost;
    use crate::testing::client_model::Packet;
    use crate::testing::scenario::Stack;

    /// The plugin with chat on in the plain format, nothing else on.
    fn plugin(config: &str) -> Stack {
        let stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        let files = [("config.toml", config), ("chat.toml", "[[formats]]\nformat = \"{name}: {message}\"\n")];
        state.core.commit(Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())))).expect("files");
        *stack.state.borrow_mut() = state;
        stack
    }

    const ON: &str = "[features]\ntablist = false\nnametags = false\nscoreboard = false\nchat = true\n";

    /// The lines of chat a player got.
    fn chat_of(host: &FakeHost, player: Uuid) -> Vec<String> {
        let texts = host.packets_to(player).into_iter().filter_map(|p| match p {
            Packet::SystemChat { text } => Some(text.plain_text()),
            _ => None,
        });
        texts.collect()
    }

    fn say(stack: &mut Stack, nick: &str, text: &str) -> bool {
        message(&stack.state, &mut stack.host, FakeHost::uuid_of(nick), nick, text, false)
    }

    #[test]
    fn receiver_with_commands_only_gets_nothing() {
        let mut stack = plugin(ON);
        let [alfa, beta, gamma, delta] = ["Alfa", "Beta", "Gamma", "Delta"].map(|nick| stack.host.join(nick));
        stack.calm();
        for (player, mode) in [(beta, ChatMode::CommandsOnly), (gamma, ChatMode::Hidden)] {
            stack.host.player_mut(player).expect("online").facts.chat_mode = mode;
        }
        assert!(say(&mut stack, "Alfa", "hello"));
        assert_eq!(chat_of(&stack.host, alfa), ["Alfa: hello"]);
        assert_eq!(chat_of(&stack.host, delta), ["Alfa: hello"]);
        assert_eq!(chat_of(&stack.host, beta), Vec::<String>::new());
        assert_eq!(chat_of(&stack.host, gamma), Vec::<String>::new());
    }

    #[test]
    fn cancelled_event_is_left_alone() {
        let mut stack = plugin(ON);
        let alfa = stack.host.join("Alfa");
        stack.calm();
        let state = stack.state.clone();
        assert!(!message(&state, &mut stack.host, alfa, "Alfa", "hello", true));
        assert_eq!(chat_of(&stack.host, alfa), Vec::<String>::new());
        // With chat off nothing is formatted and nothing is asked.
        let mut off = plugin("[features]\nchat = false\n");
        off.host.others.insert("pumboauth".into(), IpcReply::Bytes(gate::holding_answer(Hold::Free)));
        let alfa = off.host.join("Alfa");
        off.calm();
        assert!(!say(&mut off, "Alfa", "hello"));
        assert_eq!((chat_of(&off.host, alfa), off.host.others_got.len()), (Vec::new(), 0));
    }

    #[test]
    fn handler_makes_no_waiting_call_and_no_permission_call() {
        let mut stack = plugin(ON);
        for (name, answer) in [("pumboauth", Hold::Free), ("pumbofilter", Hold::Free)] {
            stack.host.others.insert(name.into(), IpcReply::Bytes(gate::holding_answer(answer)));
        }
        let [_, beta] = ["Alfa", "Beta"].map(|nick| stack.host.join(nick));
        stack.calm();
        // Beta's client stopped reading.
        stack.host.stall(beta);
        let before = (stack.host.permission_checks, stack.host.waiting_calls);
        assert!(say(&mut stack, "Alfa", "hello @Beta"));
        assert_eq!((stack.host.permission_checks, stack.host.waiting_calls), before);
        assert_eq!(chat_of(&stack.host, beta), ["Alfa: hello @Beta"]);
    }

    #[test]
    fn line_is_written_to_the_log() {
        let mut stack = plugin(ON);
        stack.host.join("Alfa");
        stack.calm();
        assert!(say(&mut stack, "Alfa", "hello <b>"));
        assert!(stack.host.log.contains(&(Level::Info, "<chat> Alfa: hello <b>".into())), "{:?}", stack.host.log);
        // A message another plugin holds is neither sent nor written.
        stack.host.others.insert("pumboauth".into(), IpcReply::Bytes(gate::holding_answer(Hold::Holding)));
        assert!(!say(&mut stack, "Alfa", "my password"));
        assert!(!stack.host.log.iter().any(|(_, line)| line.contains("my password")), "{:?}", stack.host.log);
    }

    #[test]
    fn rights_are_asked_after_a_message() {
        let mut stack = plugin(ON);
        let [alfa, _] = ["Alfa", "Beta"].map(|nick| stack.host.join(nick));
        stack.calm();
        // Four rights of each player, asked at the join and then never by themselves.
        assert_eq!(stack.host.permission_checks, 8);
        stack.ticks(200);
        assert_eq!(stack.host.permission_checks, 8);
        // Alfa gets the colors; his message after that asks his four rights again.
        stack.host.player_mut(alfa).expect("online").permissions.push("pumbotabasco:chat.color".into());
        assert!(say(&mut stack, "Alfa", "&cone"));
        stack.ticks(2);
        assert_eq!(stack.host.permission_checks, 12);
        assert!(say(&mut stack, "Alfa", "&ctwo"));
        assert_eq!(chat_of(&stack.host, alfa), ["Alfa: &cone", "Alfa: two"]);
        // Within 5 s of the last answer a message asks nothing.
        stack.ticks(2);
        assert_eq!(stack.host.permission_checks, 12);
    }
}

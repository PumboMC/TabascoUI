//! Messages of other plugins to TabascoUI:
//! `on_request` of PumpkinPIE for the own placeholders, `hello`, and
//! `actionbar-pause`. An answer only reads the state or queues an event: it
//! never runs the pump, so a message that comes in the middle of a question
//! of TabascoUI (PumpkinPIE asks from inside its own handler) finds the
//! state free and calls no other plugin back.

use std::cell::RefCell;

use pumbo_common::id::Uuid;
use serde_json::{Value, json};
use tabasco_core::api::values::Placeholder;
use tabasco_core::api::{PlayerEvent, ValueReply};
use tabasco_core::pie;

use super::NAME;
use super::host::HostBase;
use super::own::{self, Who};
use super::state::{State, with};

/// The protocol of the messages TabascoUI answers.
pub const PROTOCOL: u64 = 1;
/// The operations it answers.
pub const OPS: &[&str] = &["hello", "actionbar-pause"];
/// The longest pause of an action bar another plugin may ask for, in seconds.
pub const MAX_PAUSE_S: f64 = 3600.0;

/// The answer to a message of another plugin.
pub fn handle(state: &RefCell<State>, host: &mut impl HostBase, message: &[u8]) -> Vec<u8> {
    let request: Value = serde_json::from_slice(message).unwrap_or_default();
    let reply = match request.get("op").and_then(Value::as_str) {
        Some("on_request") => return on_request(state, host, &request),
        Some("hello") => {
            json!({ "ok": true, "plugin": NAME, "version": env!("CARGO_PKG_VERSION"), "protocol": PROTOCOL, "ops": OPS })
        }
        Some("actionbar-pause") => pause(state, host, &request),
        _ => json!({ "ok": false, "error": "unsupported op" }),
    };
    reply.to_string().into_bytes()
}

/// Another plugin shows its own action bar to a player: his action bar of
/// TabascoUI waits `seconds`. The pause waits in the queue for the next
/// run like an event of the server.
fn pause(state: &RefCell<State>, host: &mut impl HostBase, request: &Value) -> Value {
    let uuid = request.get("uuid").and_then(Value::as_str).and_then(Uuid::parse);
    let seconds = request.get("seconds").and_then(Value::as_f64).filter(|s| (0.0..=MAX_PAUSE_S).contains(s));
    let ms = seconds.and_then(|s| std::time::Duration::try_from_secs_f64(s).ok()).map(|d| d.as_millis());
    let (Some(uuid), Some(ms)) = (uuid, ms.and_then(|ms| u64::try_from(ms).ok())) else {
        return json!({ "ok": false, "error": "actionbar-pause takes a uuid and seconds from 0 to 3600" });
    };
    match with(state, host, |s| s.queue.push_back(PlayerEvent::ActionBarPause { uuid, ms })) {
        Some(()) => json!({ "ok": true }),
        None => json!({ "ok": false, "error": "TabascoUI is busy" }),
    }
}

/// PumpkinPIE asks for `%tabasco_<name>%` for a viewer: the value, or an
/// empty answer that declines (an unknown name, a viewer who is not online,
/// the memory before its first reading).
fn on_request(state: &RefCell<State>, host: &mut impl HostBase, request: &Value) -> Vec<u8> {
    let field = |key: &str| request.get(key).and_then(Value::as_str);
    if field("namespace") != Some(own::NAMESPACE) {
        return pie::answer(None);
    }
    let name = format!("{}_{}", own::NAMESPACE, field("name").unwrap_or_default());
    let placeholder = Placeholder { name, arg: field("argument").map(String::from), context: None };
    let now_ms = host.now_us() / 1_000;
    let reply = with(state, host, |s| {
        let roster = s.core.roster();
        let who = match field("viewer") {
            None => None,
            Some(nick) => {
                // The nick as written first: an offline server may have `Alfa` and `alfa`.
                let named = |same: fn(&str, &str) -> bool| roster.iter().map(|(_, p)| p).find(|p| same(&p.name, nick));
                let p = named(|a, b| a == b).or_else(|| named(str::eq_ignore_ascii_case))?;
                let world_online = roster.iter().filter(|(_, o)| o.world == p.world).count();
                Some(Who { uuid: p.uuid, name: &p.name, world: &p.world, world_online })
            }
        };
        Some(s.own.answer(now_ms, &placeholder, who, roster.len()))
    });
    match reply.flatten() {
        Some(ValueReply::Value(value)) => pie::answer(Some(&value)),
        _ => pie::answer(None),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use tabasco_core::api::config::Candidate;
    use tabasco_core::api::{Edition, GameMode, Player, PlayerEvent};

    use crate::driver::own::Own;
    use crate::driver::state::State;
    use crate::testing::FakeHost;
    use crate::testing::fake_pie::FakePie;
    use crate::testing::scenario::Stack;

    fn ask(stack: &mut Stack, request: &Value) -> Value {
        let reply = stack.host.message_to_plugin("PumpkinPIE", request.to_string().as_bytes()).unwrap_or_default();
        serde_json::from_slice(&reply).unwrap_or_default()
    }

    fn on_request(name: &str, viewer: Option<&str>) -> Value {
        json!({ "op": "on_request", "namespace": "tabasco", "id": format!("tabasco_{name}"), "name": name, "viewer": viewer, "argument": null })
    }

    #[test]
    fn on_request_during_a_question_answers() {
        let mut stack = Stack::new();
        let mut state = State::new(&stack.host.version);
        let tablist = "header = [\"%other_rank%\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n";
        state.core.commit(Candidate::from_texts([("tablist.toml".into(), tablist.into())])).expect("configured");
        *stack.state.borrow_mut() = state;
        // A rank of another plugin with a placeholder of TabascoUI in it:
        // PumpkinPIE asks TabascoUI while it answers TabascoUI.
        stack.host.pie = Some(FakePie::with(&[("%other_rank%", "[%tabasco_world%]")]));
        let alfa = stack.host.join("Alfa");
        stack.host.change_world(alfa, "minecraft:the_nether");
        stack.ticks(80);
        assert_eq!(stack.host.client(alfa).header.plain_text(), "[the_nether]");
        let asked = stack.host.pie.as_ref().map_or(0, |p| p.on_requests);
        assert!(asked > 0, "PumpkinPIE asked the plugin during a batch");
    }

    #[test]
    fn message_from_another_plugin_never_runs_the_pump() {
        let mut stack = Stack::new();
        let beta = Player {
            uuid: FakeHost::uuid_of("Beta"),
            name: "Beta".into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        };
        stack.state.borrow_mut().queue.push_back(PlayerEvent::Join(beta));
        let hello = ask(&mut stack, &json!({ "op": "hello" }));
        assert_eq!((hello["plugin"].as_str(), hello["protocol"].as_u64()), (Some("TabascoUI"), Some(1)));
        assert_eq!(hello["ops"], json!(["hello", "actionbar-pause"]));
        ask(&mut stack, &on_request("uptime", None));
        let state = stack.state.borrow();
        assert_eq!((state.queue.len(), state.core.roster().len()), (1, 0), "the event still waits");
    }

    #[test]
    fn pause_only_queues_an_event() {
        let mut stack = Stack::new();
        let alfa = FakeHost::uuid_of("Alfa");
        let pause = |uuid: &str, seconds: Value| json!({ "op": "actionbar-pause", "uuid": uuid, "seconds": seconds });
        assert_eq!(ask(&mut stack, &pause(&alfa.to_string(), json!(5))), json!({ "ok": true }));
        assert_eq!(ask(&mut stack, &pause(&format!("{:032x}", alfa.0), json!(0.5))), json!({ "ok": true }));
        let queued = vec![
            PlayerEvent::ActionBarPause { uuid: alfa, ms: 5_000 },
            PlayerEvent::ActionBarPause { uuid: alfa, ms: 500 },
        ];
        assert_eq!(stack.state.borrow().queue.iter().cloned().collect::<Vec<_>>(), queued, "nothing ran");
        for (uuid, seconds) in
            [("nope", json!(5)), ("", json!(5)), (&*alfa.to_string(), json!(-1)), (&*alfa.to_string(), json!(3601))]
        {
            let reply = ask(&mut stack, &pause(uuid, seconds));
            assert_eq!(reply["ok"], false, "{uuid} {reply}");
        }
        assert_eq!(stack.state.borrow().queue.len(), 2);
    }

    #[test]
    fn pumpkinpie_gets_the_nick_and_the_player_limit() {
        let mut stack = Stack::new();
        stack.state.borrow_mut().own = Own::new("0.2.1+26.3-26.51", 0, (20.0, 2.0), 20);
        stack.host.join("Alfa");
        stack.ticks(2);
        assert_eq!(ask(&mut stack, &on_request("name", Some("ALFA")))["on_request"]["value"], "Alfa");
        assert_eq!(ask(&mut stack, &on_request("max_players", None))["on_request"]["value"], "20");
    }

    #[test]
    fn offline_player_is_declined() {
        let mut stack = Stack::new();
        stack.state.borrow_mut().own = Own::new("0.2.1+26.3-26.51", 0, (20.0, 2.0), 20);
        stack.host.join("Alfa");
        stack.ticks(2);
        let declined = json!({ "ok": true, "on_request": {} });
        assert_eq!(ask(&mut stack, &on_request("world", Some("Ghost"))), declined);
        assert_eq!(ask(&mut stack, &on_request("nope", Some("Alfa"))), declined);
        assert_eq!(ask(&mut stack, &on_request("world", None)), declined, "a value of a player without one");
        assert_eq!(ask(&mut stack, &on_request("world", Some("ALFA")))["on_request"]["value"], "overworld");
        assert_eq!(ask(&mut stack, &on_request("tps", None))["on_request"]["value"], "20.0");
        let other = json!({ "op": "on_request", "namespace": "pumboperms", "name": "rank", "viewer": "Alfa" });
        assert_eq!(ask(&mut stack, &other), declined);
        assert_eq!(ask(&mut stack, &json!({ "op": "fill" }))["ok"], false);
    }
}

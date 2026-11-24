//! The player list module through the driver and the fake host: what every
//! client shows after world changes, reloads and answers of the sources.

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::config::Candidate;
use pumbo_tabasco_pumpkin::driver::state::State;
use pumbo_tabasco_pumpkin::testing::fake_perms::{FakePerms, PermsMode};
use pumbo_tabasco_pumpkin::testing::scenario::Stack;

const NETHER: &str = "minecraft:the_nether";

/// The real plugin with this `tablist.toml`.
fn stack(tablist: &str) -> Stack {
    let stack = Stack::new();
    let mut state = State::new(&stack.host.version);
    let files = [("tablist.toml".to_string(), tablist.to_string())];
    assert!(state.core.commit(Candidate::from_texts(files)).is_ok(), "the files load");
    *stack.state.borrow_mut() = state;
    stack
}

/// The name of the entry of `of` as the client of `viewer` draws it.
fn name(stack: &Stack, viewer: Uuid, of: Uuid) -> Option<String> {
    stack.host.client(viewer).entries.get(&of).map(|e| e.display.as_ref().map_or(e.name.clone(), |c| c.plain_text()))
}

#[test]
fn world_change_while_a_reload_waits_keeps_the_name() {
    for busy_ticks in [0_u32, 10, 40] {
        let mut s = stack("header = []\nfooter = []\nname = \"{prefix}{name}\"\nsort-by = \"\"\n");
        let mut perms = FakePerms::default();
        perms.rank("Alfa", "[Admin] ", 100);
        s.host.perms = Some(perms);
        let alfa = s.host.join("Alfa");
        let beta = s.host.join("Beta");
        s.host.change_world(beta, NETHER);
        s.ticks(200);
        assert_eq!(name(&s, alfa, alfa).as_deref(), Some("[Admin] Alfa"));
        // The owner adds {suffix} and reloads while PumboPerms is busy, and
        // Alfa walks through a portal before the value is there.
        if let Some(p) = s.host.perms.as_mut().filter(|_| busy_ticks > 0) {
            p.mode = PermsMode::Busy;
        }
        let files = [(
            "tablist.toml".to_string(),
            "header = []\nfooter = []\nname = \"{prefix}{name}{suffix}\"\nsort-by = \"\"\n".to_string(),
        )];
        assert!(s.state.borrow_mut().core.commit(Candidate::from_texts(files)).is_ok());
        s.host.change_world(alfa, NETHER);
        s.ticks(busy_ticks);
        if let Some(p) = s.host.perms.as_mut() {
            p.mode = PermsMode::Answers;
        }
        s.ticks(600);
        assert_eq!(name(&s, beta, alfa).as_deref(), Some("[Admin] Alfa"), "busy for {busy_ticks} ticks");
    }
}

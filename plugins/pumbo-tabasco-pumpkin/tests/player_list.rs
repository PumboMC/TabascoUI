//! The player list module through the driver and the fake host: what every
//! client shows after world changes, reloads and answers of the sources.

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::config::Candidate;
use pumbo_tabasco_pumpkin::driver::state::State;
use pumbo_tabasco_pumpkin::testing::FakeHost;
use pumbo_tabasco_pumpkin::testing::fake_perms::{FakePerms, PermsMode};
use pumbo_tabasco_pumpkin::testing::fake_pie::{FakePie, PieMode};
use pumbo_tabasco_pumpkin::testing::scenario::Stack;

const NETHER: &str = "minecraft:the_nether";
const OVERWORLD: &str = "minecraft:overworld";
const BASE: &str = "header = [\"Online %server_online%\"]\nfooter = [\"Ping %player_ping%\"]\nname = \"{prefix}{name}\"\nsort-by = \"%pumboperms_weight%\"\n";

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

/// Commits `config.toml` and `tablist.toml` as a reload does.
fn reload(stack: &Stack, config: &str, tablist: &str) {
    let files = [("config.toml".to_string(), config.to_string()), ("tablist.toml".to_string(), tablist.to_string())];
    assert!(stack.state.borrow_mut().core.commit(Candidate::from_texts(files)).is_ok(), "the files load");
}

/// Random runs (a fixed xorshift, so a failure comes back): joins, leaves,
/// leaves without an event, world changes, respawns, PumboPerms and PumpkinPIE
/// in every mode, reloads between several files. After each run everything
/// answers again with the base files, and every client must show the header,
/// the footer, and the name and the order of every player of its world.
#[test]
fn random_run_keeps_names_order_and_header() {
    let variants = [
        BASE.to_string(),
        "header = [\"Online %server_online% %player_health%\"]\nfooter = []\nname = \"{name}\"\nsort-by = \"\"\n".to_string(),
        format!("{BASE}disabled-worlds = [\"the_nether\"]\n"),
        "header = []\nfooter = [\"%player_ping%\", \"two\"]\nname = \"%player_health%{name}{suffix}\"\nsort-by = \"%player_ping%\"\n".to_string(),
    ];
    let configs =
        ["", "[features]\ntablist = false\n", "[placeholders]\nunresolved = \"hide\"\nglobal = [\"player_health\"]\n"];
    let nicks = ["Alfa", "Beta", "Gamma", "Delta", "Echo", "Fox"];
    let perms_modes = [PermsMode::Answers, PermsMode::Busy, PermsMode::ProxyRules, PermsMode::Errors, PermsMode::Gone];
    let pie_modes = [PieMode::Answers, PieMode::Refuses, PieMode::Fails, PieMode::Gone];
    let mut failures = Vec::new();
    for seed in 1..=3_u64 {
        let mut s = stack(BASE);
        let mut perms = FakePerms::default();
        perms.rank("Alfa", "&c[Admin] ", 100);
        perms.rank("Beta", "[VIP] ", 10);
        s.host.perms = Some(perms);
        s.host.pie =
            Some(FakePie::with(&[("%player_ping%", "5"), ("%server_online%", "9"), ("%player_health%", "20")]));
        let mut state = 0x2545_f491_4f6c_dd1d_u64.wrapping_mul(seed);
        let mut next = |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            usize::try_from(state % n as u64).unwrap_or_default()
        };
        for round in 0..60 {
            for _ in 0..(5 + next(40)) {
                let nick = nicks.get(next(nicks.len())).copied().unwrap_or("Alfa");
                let uuid = FakeHost::uuid_of(nick);
                let online = s.host.player(uuid).map(|p| p.facts.dimension.clone());
                match (next(14), online) {
                    (0..=2, None) => {
                        s.host.join(nick);
                    }
                    (3, Some(_)) => s.host.leave(uuid),
                    (4, Some(_)) => {
                        s.host.leave(uuid);
                        s.host.join(nick);
                    }
                    (5, Some(_)) => s.host.leave_during_world_change(uuid),
                    (6..=7, Some(world)) => s.host.change_world(uuid, if world == NETHER { OVERWORLD } else { NETHER }),
                    (8, Some(_)) => s.host.respawn(uuid, OVERWORLD),
                    (9, _) => {
                        let mode = perms_modes.get(next(perms_modes.len())).copied();
                        if let Some((p, mode)) = s.host.perms.as_mut().zip(mode) {
                            p.mode = mode;
                        }
                    }
                    (10, _) => {
                        let mode = pie_modes.get(next(pie_modes.len())).copied();
                        if let Some((p, mode)) = s.host.pie.as_mut().zip(mode) {
                            p.mode = mode;
                        }
                    }
                    (11, _) => {
                        let (c, v) = (next(configs.len()), next(variants.len()));
                        reload(
                            &s,
                            configs.get(c).copied().unwrap_or_default(),
                            variants.get(v).map_or(BASE, String::as_str),
                        );
                    }
                    _ => s.ticks(1 + u32::try_from(next(30)).unwrap_or_default()),
                }
            }
            // Everything works again, with the base files.
            if let Some(p) = s.host.perms.as_mut() {
                p.mode = PermsMode::Answers;
            }
            if let Some(p) = s.host.pie.as_mut() {
                p.mode = PieMode::Answers;
            }
            reload(&s, "", BASE);
            s.ticks(900);
            let online: Vec<(String, String, Uuid)> =
                s.host.online().map(|p| (p.facts.name.clone(), p.facts.dimension.clone(), p.facts.uuid)).collect();
            for (viewer, world, v) in &online {
                let client = s.host.client(*v);
                let (header, footer) = (client.header.plain_text(), client.footer.plain_text());
                if header != "Online 9" || footer != "Ping 5" {
                    failures.push(format!("seed {seed} round {round}: {viewer} has {header:?} and {footer:?}"));
                }
                for (other, _, o) in online.iter().filter(|(_, w, _)| w == world) {
                    let wanted = match other.as_str() {
                        "Alfa" => ("[Admin] Alfa".to_string(), 100),
                        "Beta" => ("[VIP] Beta".to_string(), 10),
                        nick => (nick.to_string(), 0),
                    };
                    let got = client.entries.get(o).map(|e| (name(&s, *v, *o).unwrap_or_default(), e.order));
                    if got.as_ref() != Some(&wanted) {
                        failures.push(format!("seed {seed} round {round}: {viewer} sees {other} as {got:?}"));
                    }
                }
            }
            let broken: Vec<String> = s.host.clients().flat_map(|(_, c)| c.broken.clone()).collect();
            assert_eq!(broken, Vec::<String>::new());
        }
    }
    assert_eq!(failures.iter().take(5).collect::<Vec<_>>(), Vec::<&String>::new(), "{} failures", failures.len());
}

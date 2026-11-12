//! Random runs of joins, leaves, world changes, respawns, chat and teams of
//! others (with players and with the entries of scoreboard lines) through the core with
//! the probe module, the driver and the fake host, read by a model of a
//! vanilla client for every player.

use proptest::prelude::*;
use pumbo_tabasco_core::api::Caps;
use pumbo_tabasco_core::engine::Core;
use pumbo_tabasco_pumpkin::driver::state::State;
use pumbo_tabasco_pumpkin::testing::client_model::ClientModel;
use pumbo_tabasco_pumpkin::testing::fake_perms::PermsMode;
use pumbo_tabasco_pumpkin::testing::fake_pie::PieMode;
use pumbo_tabasco_pumpkin::testing::probe_module::NETHER;
use pumbo_tabasco_pumpkin::testing::scenario::Stack;
use pumbo_tabasco_pumpkin::testing::scenario::chat::MESSAGES;
use pumbo_tabasco_pumpkin::testing::scenario::players::{Act, NICKS};
use pumbo_tabasco_pumpkin::testing::scenario::reload::CONFIGS;
use pumbo_tabasco_pumpkin::testing::scenario::teams::{Owner, TeamAct};

/// Runs of up to `len` acts.
fn acts(len: usize) -> impl Strategy<Value = Vec<Act>> {
    prop::collection::vec(act(), 1..len)
}

/// One act of a player, the server, the owner or another plugin.
fn act() -> impl Strategy<Value = Act> {
    let nick = 0..NICKS.len();
    prop_oneof![
        3 => nick.clone().prop_map(Act::Join),
        1 => nick.clone().prop_map(Act::Leave),
        2 => nick.clone().prop_map(Act::Rejoin),
        1 => nick.clone().prop_map(Act::LeaveSilently),
        2 => nick.clone().prop_map(Act::World),
        1 => nick.prop_map(Act::Respawn),
        2 => (1..40_u8).prop_map(Act::Ticks),
        1 => (0..CONFIGS.len()).prop_map(Act::Reload),
        1 => Just(Act::Restart),
        1 => prop::sample::select(vec![None, Some(PieMode::Answers), Some(PieMode::Refuses), Some(PieMode::Fails), Some(PieMode::Gone)])
            .prop_map(Act::Pie),
        1 => prop::sample::select(vec![None, Some(PermsMode::Answers), Some(PermsMode::ProxyRules), Some(PermsMode::Busy), Some(PermsMode::Gone)])
            .prop_map(Act::Perms),
        1 => (0..NICKS.len()).prop_map(Act::OnRequest),
        1 => (0..NICKS.len()).prop_map(Act::Stall),
        1 => (0..NICKS.len(), 0..MESSAGES.len()).prop_map(|(i, m)| Act::Chat(i, m)),
    ]
}

/// The console on the board of a world, or another plugin on the board of a player.
fn owner() -> impl Strategy<Value = Owner> {
    prop_oneof![Just(Owner::World(false)), Just(Owner::World(true)), (0..NICKS.len()).prop_map(Owner::Player)]
}

/// A team of the console or of another plugin: a member or the entry of a
/// scoreboard line joins or leaves, the team empties or goes.
fn team_act() -> impl Strategy<Value = Act> {
    let nick = 0..NICKS.len();
    let what = prop_oneof![
        3 => nick.clone().prop_map(TeamAct::Join),
        3 => nick.prop_map(TeamAct::Leave),
        1 => Just(TeamAct::Empty),
        1 => Just(TeamAct::Remove),
    ];
    prop_oneof![
        4 => (owner(), what).prop_map(|(owner, what)| Act::Team(owner, what)),
        2 => (owner(), 0..5_u8, any::<bool>()).prop_map(|(owner, line, join)| Act::Line(owner, line, join)),
    ]
}

fn broken(stack: &Stack) -> Vec<String> {
    stack.host.clients().flat_map(|(_, client)| client.broken.clone()).collect()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 256, failure_persistence: None, ..ProptestConfig::default() })]

    /// Teams of the console and of other plugins take players and the
    /// entries of scoreboard lines in and let them go while name tags and lines
    /// change: no client drops the connection because of PumboTabasco. Pumpkin alone breaks clients here: a player away from
    /// a world misses changes of its board and later gets a `team leave` of a
    /// member he never saw join (T2). So every break of the run has to happen
    /// in the same run on a server without the plugin too, where the teams of
    /// others get the same packets.
    #[test]
    fn random_run_with_team_commands_never_breaks_a_client(
        run in prop::collection::vec(prop_oneof![2 => act(), 3 => team_act()], 1..80),
    ) {
        let (mut stack, mut bare) = (Stack::new(), Stack::new());
        *bare.state.borrow_mut() = State { core: Core::new(Caps::pumpkin(), Vec::new()), ..State::default() };
        for act in &run {
            stack.act(act);
            // A load would bring the plugin to the server without it.
            if !matches!(act, Act::Restart) {
                bare.act(act);
            }
            prop_assert_eq!(broken(&stack), broken(&bare), "after {:?}", act);
        }
        stack.calm();
        bare.calm();
        prop_assert_eq!(broken(&stack), broken(&bare));
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn random_run_never_breaks_a_client(run in acts(60)) {
        let mut stack = Stack::new();
        for act in &run {
            stack.act(act);
            // A new connection gets a new client model: look before it can.
            prop_assert_eq!(broken(&stack), Vec::<String>::new(), "after {:?}", act);
        }
        stack.calm();
        prop_assert_eq!(broken(&stack), Vec::<String>::new());
    }

    /// Every file the plugin ships, read as at the first start: nothing in
    /// them waits for a client, also not for one that stopped reading.
    #[test]
    fn shipped_files_never_wait_for_a_client(run in acts(40)) {
        let mut stack = Stack::shipped();
        for act in &run {
            stack.act(act);
        }
        stack.calm();
        prop_assert_eq!(stack.host.waiting_calls, 0);
    }

    #[test]
    fn client_matches_the_wanted_state_when_calm(run in acts(40)) {
        let mut stack = Stack::new();
        for act in &run {
            stack.act(act);
        }
        stack.calm();
        let online: Vec<(String, String, pumbo_common::id::Uuid)> =
            stack.host.online().map(|p| (p.facts.name.clone(), p.facts.dimension.clone(), p.facts.uuid)).collect();
        for (name, world, uuid) in &online {
            let client = stack.host.client(*uuid);
            let wanted = wanted(&online, world);
            prop_assert_eq!(seen(client, &online, world), wanted, "client of {}", name);
        }
        // Other plugins get the world of every player through PumpkinPIE.
        for (name, world, _) in &online {
            let shown = world.strip_prefix("minecraft:").map(String::from);
            prop_assert_eq!(stack.on_request("world", Some(name)), shown, "world of {}", name);
        }
    }
}

/// What the probe module shows to a player in `world`.
fn wanted(online: &[(String, String, pumbo_common::id::Uuid)], world: &str) -> Vec<String> {
    let mut names: Vec<&str> = online.iter().map(|(n, _, _)| n.as_str()).collect();
    names.sort();
    let n = online.len();
    let overworld = online.iter().filter(|(_, w, _)| w != NETHER).count();
    // A player in the nether has a header of his own.
    let header = match world {
        NETHER => format!("header Nether, online {n}"),
        _ => format!("header Online: {n}, overworld {overworld}"),
    };
    let mut out = vec![header, format!("footer {}", names.join(", "))];
    out.extend(names.iter().take(15).enumerate().map(|(i, n)| format!("line {i} {n}")));
    for (other, other_world, _) in online {
        let short = if other_world == NETHER { "N" } else { "O" };
        out.push(format!("tag of {other} [{short}] "));
        if other_world == world {
            out.push(format!("order of {other} {}", i32::from(other_world == NETHER)));
        }
    }
    out
}

/// The same, read from the client of a player in `world`. Entries of an old
/// world stay with a traveller (T7) and are left out.
fn seen(client: &ClientModel, online: &[(String, String, pumbo_common::id::Uuid)], world: &str) -> Vec<String> {
    let mut out =
        vec![format!("header {}", client.header.plain_text()), format!("footer {}", client.footer.plain_text())];
    // `tb_sb`, or `tb_sb2`, … after a repair or a load with players online.
    if let Some(objective) = client.sidebar.clone().filter(|o| o.starts_with("tb_sb")) {
        for i in 0..15 {
            let entry = format!("§{i:x}");
            match client.team_look(&format!("tb_l{i}")) {
                Some(look) if client.scores.contains_key(&(entry, objective.clone())) => {
                    out.push(format!("line {i} {}", look.prefix.plain_text()));
                }
                _ => break,
            }
        }
    }
    for (other, other_world, uuid) in online {
        let prefix = client.team_of(other).and_then(|team| client.team_look(team)).map(|l| l.prefix.plain_text());
        out.push(format!("tag of {other} {}", prefix.unwrap_or_default()));
        if let Some(entry) = client.entries.get(uuid).filter(|_| other_world == world) {
            out.push(format!("order of {other} {}", entry.order));
        }
    }
    out
}

#[test]
fn acts_cover_every_actor() {
    let mut stack = Stack::new();
    let acts = [
        Act::Join(0),
        Act::Pie(Some(PieMode::Answers)),
        Act::Perms(Some(PermsMode::Answers)),
        Act::Join(4),
        Act::World(0),
        Act::Respawn(0),
        Act::Pie(Some(PieMode::Refuses)),
        Act::Perms(Some(PermsMode::ProxyRules)),
        Act::Rejoin(4),
        Act::Restart,
        Act::Pie(None),
        Act::OnRequest(0),
        Act::Stall(0),
        Act::Chat(4, 1),
        Act::Team(Owner::World(false), TeamAct::Join(0)),
        Act::Team(Owner::Player(0), TeamAct::Join(0)),
        Act::Team(Owner::World(false), TeamAct::Empty),
        Act::Team(Owner::Player(0), TeamAct::Remove),
        Act::Line(Owner::World(false), 0, true),
        Act::Line(Owner::World(false), 0, false),
        Act::LeaveSilently(4),
    ];
    for act in acts {
        stack.act(&act);
    }
    stack.calm();
    assert_eq!(broken(&stack), Vec::<String>::new());
    assert_eq!(stack.host.online().count(), 1);
    let lines: Vec<String> = stack.host.clients().flat_map(|(_, c)| c.chat.iter().map(|t| t.plain_text())).collect();
    assert!(lines.iter().any(|l| l.starts_with("alfa: <red>&chi @Beta")), "{lines:?}");
}

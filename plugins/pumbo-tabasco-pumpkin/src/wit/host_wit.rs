//! The host traits of the driver, as calls of the Pumpkin plugin API.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::Instant;

use pumbo_common::id::Uuid;
use pumpkin_plugin_api::boss_bar::{BossBar, BossBarColor, BossBarDivision};
use pumpkin_plugin_api::common::GameMode as ApiGameMode;
use pumpkin_plugin_api::ipc;
use pumpkin_plugin_api::logging::{LogLevel, log};
use pumpkin_plugin_api::player::ChatMode as ApiChatMode;
use pumpkin_plugin_api::scoreboard::{
    CollisionRule, DisplaySlot, NametagVisibility, NumberFormat, RenderType, Scoreboard, TeamSettings,
};
use pumpkin_plugin_api::text::TextComponent;
use pumpkin_plugin_api::{Player, Server};

use pumbo_tabasco_core::api::Text;

use super::component::{component, named};
use crate::driver::host::{
    BarColor, BarId, BarLook, BarStyle, Board, ChatMode, Edition, GameMode, Host, HostBars, HostBase, HostBoards,
    HostChat, HostTab, IpcReply, Level, PlayerFacts, TeamLook,
};

/// The server, as the driver sees it during one call into the plugin.
pub struct WitHost<'a> {
    server: &'a Server,
}

impl<'a> WitHost<'a> {
    pub fn new(server: &'a Server) -> Self {
        WitHost { server }
    }

    fn player(&self, uuid: Uuid) -> Option<Player> {
        let (high, low) = uuid.high_low();
        self.server.get_player_by_uuid(pumpkin_plugin_api::uuid::Uuid { high, low })
    }

    /// The scoreboard of a board; a Bedrock player has none of the Java kind.
    fn scoreboard(&self, board: &Board) -> Option<Scoreboard> {
        match board {
            Board::Player(uuid) => self.player(*uuid)?.as_java().map(|java| java.get_scoreboard()),
            Board::World(dimension) => self
                .server
                .get_all_worlds()
                .into_iter()
                .find(|w| w.get_dimension() == *dimension)
                .map(|w| w.get_scoreboard()),
        }
    }
}

thread_local! {
    /// The boss bars of the plugin. A bar leaves the map for a call of the
    /// host and comes back after it, so nothing is borrowed during the call.
    static BARS: RefCell<(u32, BTreeMap<u32, BossBar>)> = const { RefCell::new((0, BTreeMap::new())) };
}

fn take_bar(bar: BarId) -> Option<BossBar> {
    BARS.with(|b| b.try_borrow_mut().ok().and_then(|mut b| b.1.remove(&bar.0)))
}

fn put_bar(bar: BarId, handle: BossBar) {
    BARS.with(|b| {
        if let Ok(mut b) = b.try_borrow_mut() {
            b.1.insert(bar.0, handle);
        }
    });
}

/// The UUID of a player of the API.
pub fn uuid(player: &Player) -> Uuid {
    let id = player.get_id();
    Uuid::from_high_low(id.high, id.low)
}

/// What the driver needs to know about a player.
pub fn facts(player: &Player) -> PlayerFacts {
    let java = player.as_java();
    let world = player.get_world();
    PlayerFacts {
        uuid: uuid(player),
        name: player.get_name(),
        edition: if java.is_some() { Edition::Java } else { Edition::Bedrock },
        dimension: world.get_dimension(),
        world_name: world.get_name(),
        game_mode: match player.get_gamemode() {
            ApiGameMode::Survival => GameMode::Survival,
            ApiGameMode::Creative => GameMode::Creative,
            ApiGameMode::Adventure => GameMode::Adventure,
            ApiGameMode::Spectator => GameMode::Spectator,
        },
        chat_mode: match java.map(|j| j.get_settings().chat_mode) {
            Some(ApiChatMode::CommandsOnly) => ChatMode::CommandsOnly,
            Some(ApiChatMode::Hidden) => ChatMode::Hidden,
            _ => ChatMode::Full,
        },
    }
}

impl HostBase for WitHost<'_> {
    fn now_us(&self) -> u64 {
        static START: OnceLock<Instant> = OnceLock::new();
        u64::try_from(START.get_or_init(Instant::now).elapsed().as_micros()).unwrap_or(u64::MAX)
    }

    fn version(&self) -> String {
        self.server.get_sys_info().pumpkin_version
    }

    fn players(&self) -> Vec<PlayerFacts> {
        self.server.get_all_players().iter().map(facts).collect()
    }

    fn ping(&self, player: Uuid) -> u32 {
        self.player(player).map_or(0, |p| p.get_ping())
    }

    fn has_permission(&mut self, player: Uuid, node: &str) -> bool {
        self.player(player).is_some_and(|p| p.has_permission(node))
    }

    fn ipc(&mut self, to: &str, message: &[u8]) -> IpcReply {
        match ipc::send_ipc_message(to, message) {
            Err(()) => IpcReply::Missing,
            Ok(Err(error)) => IpcReply::Failed(error),
            Ok(Ok(bytes)) => IpcReply::Bytes(bytes),
        }
    }

    fn log(&mut self, level: Level, line: &str) {
        let level = match level {
            Level::Debug => LogLevel::Debug,
            Level::Info => LogLevel::Info,
            Level::Warn => LogLevel::Warn,
            Level::Error => LogLevel::Error,
        };
        log(level, line);
    }
}

impl HostTab for WitHost<'_> {
    fn header_footer(&mut self, player: Uuid, header: &Text, footer: &Text) {
        if let Some(p) = self.player(player) {
            p.set_tab_list_header_footer(component(header), component(footer));
        }
    }

    fn tab_name(&mut self, player: Uuid, name: Option<&Text>) {
        if let Some(p) = self.player(player) {
            p.set_tab_list_name(name.map(component));
        }
    }

    fn tab_order(&mut self, player: Uuid, order: i32) {
        if let Some(p) = self.player(player) {
            p.set_tab_list_order(order);
        }
    }

    fn tab_latency(&mut self, player: Uuid, ms: i32) {
        if let Some(p) = self.player(player) {
            p.set_tab_list_latency(ms);
        }
    }
}

impl HostChat for WitHost<'_> {
    fn action_bar(&mut self, player: Uuid, text: &Text) {
        if let Some(p) = self.player(player) {
            p.show_actionbar(component(text));
        }
    }

    fn system_message(&mut self, player: Uuid, text: &Text) {
        if let Some(p) = self.player(player) {
            p.send_system_message(component(text), false);
        }
    }
}

fn settings(team: &str, look: &TeamLook) -> TeamSettings {
    TeamSettings {
        display_name: TextComponent::text(team),
        friendly_fire: true,
        see_friendly_invisibles: false,
        nametag_visibility: NametagVisibility::Always,
        collision_rule: CollisionRule::Always,
        color: named(look.color),
        prefix: component(&look.prefix),
        suffix: component(&look.suffix),
    }
}

impl HostBoards for WitHost<'_> {
    fn team_create(&mut self, board: &Board, team: &str, look: &TeamLook) {
        if let Some(sb) = self.scoreboard(board) {
            sb.create_team(team, settings(team, look));
        }
    }

    fn team_update(&mut self, board: &Board, team: &str, look: &TeamLook) {
        if let Some(sb) = self.scoreboard(board) {
            sb.update_team(team, settings(team, look));
        }
    }

    fn team_add(&mut self, board: &Board, team: &str, entry: &str) {
        if let Some(sb) = self.scoreboard(board) {
            sb.add_player_to_team(team, entry);
        }
    }

    fn team_remove(&mut self, board: &Board, team: &str) {
        if let Some(sb) = self.scoreboard(board) {
            sb.remove_team(team);
        }
    }

    fn team_of(&self, board: &Board, entry: &str) -> Option<String> {
        self.scoreboard(board)?.get_player_team(entry)
    }

    fn teams(&self, board: &Board) -> Vec<String> {
        self.scoreboard(board).map(|sb| sb.get_teams()).unwrap_or_default()
    }

    fn team_members(&self, board: &Board, team: &str) -> Vec<String> {
        self.scoreboard(board).map(|sb| sb.get_team_players(team)).unwrap_or_default()
    }

    fn objective_add(&mut self, board: &Board, objective: &str, title: &Text) {
        if let Some(sb) = self.scoreboard(board) {
            sb.add_objective(objective, component(title), RenderType::Integer, Some(NumberFormat::Blank));
        }
    }

    fn objective_title(&mut self, board: &Board, objective: &str, title: &Text) {
        if let Some(sb) = self.scoreboard(board) {
            sb.update_objective(objective, component(title), RenderType::Integer, Some(NumberFormat::Blank));
        }
    }

    fn objective_remove(&mut self, board: &Board, objective: &str) {
        if let Some(sb) = self.scoreboard(board) {
            sb.remove_objective(objective);
        }
    }

    fn sidebar_show(&mut self, board: &Board, objective: &str) {
        if let Some(sb) = self.scoreboard(board) {
            sb.set_display_slot(DisplaySlot::Sidebar, objective);
        }
    }

    fn score_set(&mut self, board: &Board, entry: &str, objective: &str, value: i32) {
        if let Some(sb) = self.scoreboard(board) {
            sb.update_score(entry, objective, value, None);
        }
    }

    fn score_remove(&mut self, board: &Board, entry: &str, objective: &str) {
        if let Some(sb) = self.scoreboard(board) {
            sb.remove_score(entry, objective);
        }
    }
}

fn bar_color(color: BarColor) -> BossBarColor {
    match color {
        BarColor::Pink => BossBarColor::Pink,
        BarColor::Blue => BossBarColor::Blue,
        BarColor::Red => BossBarColor::Red,
        BarColor::Green => BossBarColor::Green,
        BarColor::Yellow => BossBarColor::Yellow,
        BarColor::Purple => BossBarColor::Purple,
        BarColor::White => BossBarColor::White,
    }
}

fn bar_division(style: BarStyle) -> BossBarDivision {
    match style {
        BarStyle::Solid => BossBarDivision::NoDivision,
        BarStyle::Notches6 => BossBarDivision::Notches6,
        BarStyle::Notches10 => BossBarDivision::Notches10,
        BarStyle::Notches12 => BossBarDivision::Notches12,
        BarStyle::Notches20 => BossBarDivision::Notches20,
    }
}

impl HostBars for WitHost<'_> {
    fn bar_new(&mut self, title: &Text, look: BarLook) -> BarId {
        let handle = BossBar::new(component(title), bar_color(look.color), bar_division(look.style));
        let id = BARS.with(|b| {
            b.try_borrow_mut()
                .map(|mut b| {
                    b.0 = b.0.wrapping_add(1);
                    b.0
                })
                .unwrap_or(0)
        });
        put_bar(BarId(id), handle);
        BarId(id)
    }

    fn bar_add(&mut self, bar: BarId, player: Uuid) {
        let (Some(handle), Some(p)) = (take_bar(bar), self.player(player)) else { return };
        handle.add_player(p);
        put_bar(bar, handle);
    }

    fn bar_title(&mut self, bar: BarId, title: &Text) {
        let Some(handle) = take_bar(bar) else { return };
        handle.set_title(component(title));
        put_bar(bar, handle);
    }

    fn bar_progress(&mut self, bar: BarId, progress: f32) {
        let Some(handle) = take_bar(bar) else { return };
        handle.set_health(progress);
        put_bar(bar, handle);
    }

    fn bar_look(&mut self, bar: BarId, look: BarLook) {
        let Some(handle) = take_bar(bar) else { return };
        handle.set_color(bar_color(look.color));
        handle.set_division(bar_division(look.style));
        put_bar(bar, handle);
    }

    fn bar_drop(&mut self, bar: BarId) {
        // Dropping the handle removes the bar from every player on it.
        drop(take_bar(bar));
    }
}

/// The binding is a whole host: the plugin file does not build while one of
/// the traits of `Host` is missing.
const fn wit_host_is_a_whole_host<H: Host>() {}
const _: () = wit_host_is_a_whole_host::<WitHost<'static>>();

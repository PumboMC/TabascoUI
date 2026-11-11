//! The host traits of the driver, as calls of the Pumpkin plugin API.

use std::sync::OnceLock;
use std::time::Instant;

use pumbo_common::id::Uuid;
use pumpkin_plugin_api::common::GameMode as ApiGameMode;
use pumpkin_plugin_api::ipc;
use pumpkin_plugin_api::logging::{LogLevel, log};
use pumpkin_plugin_api::player::ChatMode as ApiChatMode;
use pumpkin_plugin_api::{Player, Server};

use crate::driver::host::{ChatMode, Edition, GameMode, HostBase, IpcReply, Level, PlayerFacts};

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

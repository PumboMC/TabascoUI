//! Registration of the plugin with Pumpkin.

use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex};

use pumpkin_plugin_api::logging::{LogLevel, log};
use pumpkin_plugin_api::permissions::{FS_READ_DATA, FS_WRITE_DATA, SYS_INFO_RAM};
use pumpkin_plugin_api::{Context, Plugin, PluginMetadata, Server, register_plugin, scheduler};

use super::host_wit::WitHost;
use super::{commands, events};
use crate::driver::state::{Shared, State};
use crate::driver::{ipc, lifecycle, pump};

/// The state of the driver. A `static`: on wasm32-wasip3 every call into the
/// plugin starts with thread-locals of its own. Every entry only tries its
/// lock and never holds it across an `.await` (`driver::state::with`).
pub static STATE: LazyLock<Shared> = LazyLock::new(Shared::default);

/// The server, for messages of other plugins, which come without it. A
/// shared handle, taken out before a call, so the lock is never held then.
static SERVER: Mutex<Option<Arc<Server>>> = Mutex::new(None);

fn server() -> Option<Arc<Server>> {
    SERVER.try_lock().ok().and_then(|s| s.clone())
}

fn set_server(server: Option<Server>) {
    if let Ok(mut s) = SERVER.try_lock() {
        *s = server.map(Arc::new);
    }
}

pub struct TabascoUi;

impl Plugin for TabascoUi {
    fn new() -> Self {
        TabascoUi
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "tabasco".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: vec!["Patryk Skoczylas".into()],
            description: "Player list, name tags, scoreboard, action bar and chat".into(),
            dependencies: vec![],
            // The config files in the data folder, and the memory of the
            // machine for its own placeholders.
            permissions: vec![FS_READ_DATA.into(), FS_WRITE_DATA.into(), SYS_INFO_RAM.into()],
        }
    }

    async fn on_load(&self, context: Context) -> Result<(), String> {
        let dir = context.get_data_folder();
        let server = context.get_server();
        set_server(Some(context.get_server()));
        // The configuration, then the players online already (`plugin load`
        // on a running server) with the teams the server holds for them.
        lifecycle::start(&STATE, &mut WitHost::new(&server), Path::new(&dir));
        commands::register(&context, &dir).await;
        events::register(&context);
        scheduler::schedule_repeating_task(1, 1, |server| async move {
            pump::tick(&STATE, &mut WitHost::new(&server)).await;
        });
        let pumpkin = server.get_sys_info().pumpkin_version;
        // The short names the start registered, which an older config.toml may still give as /pt.
        let aliases = STATE
            .try_lock()
            .map(|s| s.aliases.iter().map(|a| format!(", /{a}")).collect::<String>())
            .unwrap_or_default();
        log(
            LogLevel::Info,
            &format!(
                "TabascoUI {} loaded on Pumpkin {pumpkin} (commands /tabasco{aliases})",
                env!("CARGO_PKG_VERSION")
            ),
        );
        Ok(())
    }

    /// `on_request` of PumpkinPIE and `hello`; never runs the pump.
    async fn handle_ipc_message(&self, _sender: String, message: Vec<u8>) -> Result<Vec<u8>, String> {
        match server() {
            Some(server) => Ok(ipc::handle(&STATE, &mut WitHost::new(&server), &message)),
            None => Err("TabascoUI is not loaded".into()),
        }
    }

    /// Header, scoreboard and names go, one round of calls per player.
    async fn on_unload(&self, context: Context) -> Result<(), String> {
        set_server(None);
        let server = context.get_server();
        lifecycle::stop(&STATE, &mut WitHost::new(&server));
        if let Ok(mut s) = STATE.try_lock() {
            *s = State::default();
        }
        Ok(())
    }
}

register_plugin!(TabascoUi);

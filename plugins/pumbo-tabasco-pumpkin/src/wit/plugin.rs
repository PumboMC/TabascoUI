//! Registration of the plugin with Pumpkin.

use std::cell::RefCell;
use std::path::Path;

use pumpkin_plugin_api::logging::{LogLevel, log};
use pumpkin_plugin_api::permissions::{FS_READ_DATA, FS_WRITE_DATA, SYS_INFO_RAM};
use pumpkin_plugin_api::scheduler::SchedulerExt;
use pumpkin_plugin_api::{Context, Plugin, PluginMetadata, Server, register_plugin};

use super::host_wit::WitHost;
use super::{commands, events};
use crate::driver::state::State;
use crate::driver::{ipc, lifecycle, pump};

thread_local! {
    /// The state of the driver; every entry takes it with `try_borrow_mut`.
    pub static STATE: RefCell<State> = RefCell::new(State::default());
    /// The server, for messages of other plugins, which come without it.
    static SERVER: RefCell<Option<Server>> = const { RefCell::new(None) };
}

pub struct PumboTabasco;

impl Plugin for PumboTabasco {
    fn new() -> Self {
        PumboTabasco
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "pumbotabasco".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: vec!["Patryk Skoczylas".into()],
            description: "Player list, name tags, scoreboard, action bar and chat".into(),
            dependencies: vec![],
            // The config files in the data folder, and the memory of the
            // machine for its own placeholders.
            permissions: vec![FS_READ_DATA.into(), FS_WRITE_DATA.into(), SYS_INFO_RAM.into()],
        }
    }

    fn on_load(&self, context: Context) -> Result<(), String> {
        let dir = context.get_data_folder();
        let server = context.get_server();
        SERVER.with(|s| *s.borrow_mut() = Some(context.get_server()));
        // The configuration, then the players online already (`plugin load`
        // on a running server) with the teams the server holds for them.
        STATE.with(|state| lifecycle::start(state, &mut WitHost::new(&server), Path::new(&dir)));
        commands::register(&context, &dir);
        events::register(&context)?;
        context.schedule_repeating_task(1, 1, |server| {
            STATE.with(|state| pump::tick(state, &mut WitHost::new(&server)));
        });
        let pumpkin = server.get_sys_info().pumpkin_version;
        // The short names the start registered, which an older config.toml may still give as /pt.
        let aliases = STATE.with(|state| {
            state
                .try_borrow()
                .map(|s| s.aliases.iter().map(|a| format!(", /{a}")).collect::<String>())
                .unwrap_or_default()
        });
        log(
            LogLevel::Info,
            &format!(
                "PumboTabasco {} loaded on Pumpkin {pumpkin} (commands /pumbotabasco{aliases})",
                env!("CARGO_PKG_VERSION")
            ),
        );
        Ok(())
    }

    /// `on_request` of PumpkinPIE and `hello`; never runs the pump.
    fn handle_ipc_message(&self, _sender: String, message: Vec<u8>) -> Result<Vec<u8>, String> {
        SERVER.with(|server| match server.try_borrow().ok().as_ref().and_then(|s| s.as_ref()) {
            Some(server) => Ok(STATE.with(|state| ipc::handle(state, &mut WitHost::new(server), &message))),
            None => Err("PumboTabasco is not loaded".into()),
        })
    }

    /// Header, scoreboard and names go, one round of calls per player.
    fn on_unload(&self, context: Context) -> Result<(), String> {
        SERVER.with(|s| *s.borrow_mut() = None);
        let server = context.get_server();
        STATE.with(|state| {
            lifecycle::stop(state, &mut WitHost::new(&server));
            if let Ok(mut s) = state.try_borrow_mut() {
                *s = State::default();
            }
        });
        Ok(())
    }
}

register_plugin!(PumboTabasco);

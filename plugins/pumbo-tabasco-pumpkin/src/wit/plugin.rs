//! Registration of the plugin with Pumpkin.

use std::cell::RefCell;
use std::path::Path;

use pumpkin_plugin_api::logging::{LogLevel, log};
use pumpkin_plugin_api::permissions::{FS_READ_DATA, FS_WRITE_DATA, SYS_INFO_RAM};
use pumpkin_plugin_api::scheduler::SchedulerExt;
use pumpkin_plugin_api::{Context, Plugin, PluginMetadata, register_plugin};

use super::host_wit::WitHost;
use super::{commands, events};
use crate::driver::state::State;
use crate::driver::{lifecycle, pump};

thread_local! {
    /// The state of the driver; every entry takes it with `try_borrow_mut`.
    pub static STATE: RefCell<State> = RefCell::new(State::default());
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
            description: "Player list, name tags, sidebar, action bar and chat".into(),
            dependencies: vec![],
            // The config files in the data folder, and the memory of the
            // machine for its own placeholders.
            permissions: vec![FS_READ_DATA.into(), FS_WRITE_DATA.into(), SYS_INFO_RAM.into()],
        }
    }

    fn on_load(&self, context: Context) -> Result<(), String> {
        let dir = context.get_data_folder();
        let server = context.get_server();
        // The configuration, then the players online already (`plugin load`
        // on a running server) with the teams the server holds for them.
        STATE.with(|state| lifecycle::start(state, &mut WitHost::new(&server), Path::new(&dir)));
        commands::register(&context, &dir);
        events::register(&context)?;
        context.schedule_repeating_task(1, 1, |server| {
            STATE.with(|state| pump::tick(state, &mut WitHost::new(&server)));
        });
        let pumpkin = server.get_sys_info().pumpkin_version;
        log(
            LogLevel::Info,
            &format!(
                "PumboTabasco {} loaded on Pumpkin {pumpkin} (commands /pumbotabasco, /pt)",
                env!("CARGO_PKG_VERSION")
            ),
        );
        Ok(())
    }

    /// Header, sidebar and names go, one round of calls per player.
    fn on_unload(&self, context: Context) -> Result<(), String> {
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

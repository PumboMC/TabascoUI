//! Registration of the plugin with Pumpkin.

use std::cell::RefCell;
use std::path::Path;

use pumpkin_plugin_api::logging::{LogLevel, log};
use pumpkin_plugin_api::permissions::{FS_READ_DATA, FS_WRITE_DATA};
use pumpkin_plugin_api::scheduler::SchedulerExt;
use pumpkin_plugin_api::{Context, Plugin, PluginMetadata, register_plugin};

use super::host_wit::{WitHost, facts};
use super::{commands, events};
use crate::driver::files::{self, SHIPPED};
use crate::driver::host::{HostBase, Level};
use crate::driver::pump;
use crate::driver::state::{State, with};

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
            // The config files in the data folder.
            permissions: vec![FS_READ_DATA.into(), FS_WRITE_DATA.into()],
        }
    }

    fn on_load(&self, context: Context) -> Result<(), String> {
        let dir = context.get_data_folder();
        let server = context.get_server();
        // The configuration before the commands and the players that need it.
        STATE.with(|state| {
            let host = &mut WitHost::new(&server);
            let version = host.version();
            let start = |s: &mut State| {
                *s = State::new(&version);
                let mut log = files::start(Path::new(&dir), SHIPPED, &mut s.core);
                log.extend(s.workarounds.warning(&version).map(|line| (Level::Warn, line)));
                log
            };
            for (level, line) in with(state, host, start).unwrap_or_default() {
                host.log(level, &line);
            }
        });
        commands::register(&context, &dir);
        events::register(&context)?;
        // Players online already (`plugin load` on a running server).
        for player in server.get_all_players() {
            let facts = facts(&player);
            STATE.with(|state| pump::joined(state, &mut WitHost::new(&server), &facts));
        }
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

    fn on_unload(&self, _context: Context) -> Result<(), String> {
        STATE.with(|state| {
            if let Ok(mut s) = state.try_borrow_mut() {
                *s = State::default();
            }
        });
        Ok(())
    }
}

register_plugin!(PumboTabasco);

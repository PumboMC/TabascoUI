//! Registration of the plugin with Pumpkin.

use pumpkin_plugin_api::logging::{LogLevel, log};
use pumpkin_plugin_api::{Context, Plugin, PluginMetadata, register_plugin};

use super::commands;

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
            description: "Player list, name tags, sidebar, bars and chat".into(),
            dependencies: vec![],
            permissions: vec![],
        }
    }

    fn on_load(&self, context: Context) -> Result<(), String> {
        commands::register(&context);
        let pumpkin = context.get_server().get_sys_info().pumpkin_version;
        log(
            LogLevel::Info,
            &format!(
                "PumboTabasco {} loaded on Pumpkin {pumpkin} (commands /pumbotabasco, /pt)",
                env!("CARGO_PKG_VERSION")
            ),
        );
        Ok(())
    }
}

register_plugin!(PumboTabasco);

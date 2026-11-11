//! Registration of the plugin with Pumpkin.

use pumpkin_plugin_api::{Plugin, PluginMetadata, register_plugin};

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
}

register_plugin!(PumboTabasco);

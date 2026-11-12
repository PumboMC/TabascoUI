//! The plugin on Pumpkin without the plugin API: everything here is plain Rust
//! and tested natively; `wit` only calls it.

pub mod apply;
pub mod chat;
pub mod chat_gates;
pub mod commands;
pub mod component_plan;
pub mod dump;
pub mod files;
pub mod host;
pub mod ipc;
pub mod lifecycle;
pub mod members;
pub mod own;
pub mod perms_link;
pub mod pie_link;
pub mod ping;
pub mod players;
pub mod pump;
pub mod quirks;
pub mod scoreboard;
pub mod source;
pub mod state;
pub mod stats;
pub mod suggestions;
pub mod waiting;

use std::sync::OnceLock;

use pumbo_common::lang::{Bundle, COMMON, Lang};
use pumbo_tabasco_core::config::format;

/// Name of the plugin on Pumpkin: data folder, permission namespace, `ipc` name.
pub const PLUGIN: &str = "pumbotabasco";
/// The name players see.
pub const NAME: &str = "PumboTabasco";

const LANG_FILES: [(&str, &str); 2] =
    [("en", include_str!("../../lang/en.toml")), ("pl", include_str!("../../lang/pl.toml"))];

/// Messages of the Pumpkin layer. `Bundle` wants text that lives as long as the
/// plugin, so the TOML files are converted once and kept.
pub fn bundle() -> Bundle {
    static TEXTS: OnceLock<Vec<String>> = OnceLock::new();
    static FILES: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    let files = FILES.get_or_init(|| {
        let texts = TEXTS
            .get_or_init(|| LANG_FILES.iter().map(|(_, toml)| format::lang_text(toml).unwrap_or_default()).collect());
        LANG_FILES.iter().zip(texts).map(|((code, _), text)| (*code, text.as_str())).collect()
    });
    Bundle { name: PLUGIN, files }
}

/// Every message bundle, in load order.
pub fn bundles() -> [Bundle; 2] {
    [COMMON, bundle()]
}

/// The built-in messages in `code` (English where a message has no translation).
pub fn lang(code: &str) -> Lang {
    Lang::load(&bundles(), code, None).0
}

#[cfg(test)]
mod tests {
    use pumbo_common::lang::{Lang, check_bundle};
    use pumbo_common::style;

    use super::*;

    #[test]
    fn messages_are_complete_in_every_language() {
        assert_eq!(check_bundle(&bundle()), Vec::<String>::new());
        for code in ["en", "pl"] {
            let (lang, warnings) = Lang::load(&bundles(), code, None);
            assert!(warnings.is_empty(), "{warnings:?}");
            assert_eq!(lang.get("prefix"), style::prefix_code(NAME, style::BRAND));
        }
    }

    #[test]
    fn message_template_loads_without_warnings() {
        for code in ["en", "pl"] {
            let template = Lang::template(&bundles(), code);
            let (_, warnings) = Lang::load(&bundles(), code, Some(&template));
            assert!(warnings.is_empty(), "{warnings:?}");
        }
    }

    #[test]
    fn texts_are_frozen_once() {
        let (first, second) = (bundle(), bundle());
        assert!(std::ptr::eq(first.files, second.files));
        for ((_, a), (_, b)) in first.files.iter().zip(second.files) {
            assert!(std::ptr::eq(*a, *b));
        }
    }
}

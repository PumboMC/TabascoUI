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

use std::collections::BTreeMap;
use std::sync::OnceLock;

use pumbo_common::lang::{self, Bundle, COMMON, Lang};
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

/// The messages in `code` with the file of the owner (`lang/<code>.toml` in
/// the data folder) over the built-in ones, and what in it was not used.
pub fn lang_with(code: &str, file: Option<&str>) -> (Lang, Vec<String>) {
    let user = file.map(|text| format::lang_text(text).unwrap_or_default());
    let (lang, warnings) = Lang::load(&bundles(), code, user.as_deref());
    (lang, warnings.iter().map(ToString::to_string).collect())
}

/// The file of the messages in `code` in the data folder.
pub fn lang_file(code: &str) -> String {
    format!("lang/{code}.toml")
}

/// The built-in languages, each with the file of its messages in the data folder.
pub fn lang_files() -> impl Iterator<Item = (&'static str, String)> {
    LANG_FILES.iter().map(|(code, _)| (*code, lang_file(code)))
}

/// The file of the messages of every built-in language, as the first start
/// writes it: the messages every Pumbo plugin shares, then the own ones, each
/// in that language where it has one.
pub fn lang_templates() -> Vec<(String, String)> {
    LANG_FILES.iter().map(|(code, own)| (lang_file(code), lang_template(code, own))).collect()
}

/// The top of a file of messages; `{file}` is its name.
const LANG_HEADER: &str = "\
# ══════════════════════════════════════════════════════════════
#  PumboTabasco · {file} · the messages of the plugin
#  Apply changes:  /ui reload   (which file: language in config.toml)
#  \"\" turns a message off. prefix stands before a message to a player
#  about his own screen; \"\" puts a dot there. Replies to /ui get [UI].
#  {0}, {1}, … are values and {nl} starts a new line. Messages of a
#  new version are added at the end of this file.
# ══════════════════════════════════════════════════════════════

# ── Every Pumbo plugin ────────────────────────────────────────
";

fn lang_template(code: &str, own: &str) -> String {
    let mut out = LANG_HEADER.replace("{file}", &lang_file(code));
    let common = COMMON.file(code).or_else(|| COMMON.files.first().map(|(_, text)| *text)).unwrap_or_default();
    let shared: BTreeMap<String, String> = lang::parse(common).unwrap_or_default().into_iter().collect();
    for (key, text) in &shared {
        out.push_str(&format!("{key} = {}\n", format::quoted(text)));
    }
    out.push_str("\n# ── PumboTabasco ─────────────────────────────────────────────\n");
    let own: Vec<&str> = own.lines().skip_while(|line| line.starts_with('#')).collect();
    out.push_str(&own.join("\n"));
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use pumbo_common::lang::{Lang, check_bundle};

    use super::*;

    #[test]
    fn messages_are_complete_in_every_language() {
        assert_eq!(check_bundle(&bundle()), Vec::<String>::new());
        for code in ["en", "pl"] {
            let (lang, warnings) = Lang::load(&bundles(), code, None);
            assert!(warnings.is_empty(), "{warnings:?}");
            // messages to a player start with a dot; replies to /ui with [UI]
            assert_eq!(lang.get("prefix"), "");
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

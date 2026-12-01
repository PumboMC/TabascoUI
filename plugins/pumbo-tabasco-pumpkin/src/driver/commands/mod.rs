//! `/pumbotabasco` and `/pt`: routing, permissions and the help. One
//! subcommand per file.

pub mod cpu;
pub mod dump;
pub mod export;
pub mod import;
pub mod pack;
pub mod parse;
pub mod reload;
pub mod resync;
pub mod toggle;
pub mod version;

use std::cell::RefCell;
use std::path::Path;

use pumbo_common::command::{Commands, Dispatch, Sub};
use pumbo_common::help::Help;
use pumbo_common::id::Uuid;
use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::style;
use pumbo_common::text::Args;

use super::host::Host;
use super::state::{State, with};
use super::{NAME, PLUGIN};

/// What a subcommand runs.
#[derive(Debug, Clone, Copy)]
pub enum Run {
    Version,
    Dump,
    Resync,
    Reload,
    Parse,
    Toggle,
    Cpu,
    Pack,
    Export,
    Import,
}

/// The sender of a command.
pub struct Sender<'a> {
    pub lang: &'a Lang,
    /// The console gets the help on one page, without colours.
    pub console: bool,
    /// Whether the sender has a Pumpkin permission node (`pumbotabasco:command`).
    pub allowed: &'a dyn Fn(&str) -> bool,
    /// The data folder of the plugin.
    pub dir: &'a Path,
    /// The player who sent it; `None` for the console.
    pub player: Option<Uuid>,
}

/// The subcommands; `/pt` and `/pumbotabasco` share them.
pub fn tree() -> Commands<Run> {
    Commands::new("tabasco")
        .label("/pumbotabasco")
        .short_alias("/pt")
        .with(Sub::new("version", "command", Run::Version).description("version-description"))
        .with(dump::sub())
        .with(resync::sub())
        .with(reload::sub())
        .with(parse::sub())
        .with(toggle::sub())
        .with(cpu::sub())
        .with(pack::sub())
        .with(export::sub())
        .with(import::sub())
}

/// The messages in the language of `config.toml`.
pub fn language(state: &RefCell<State>) -> Lang {
    let code = state.try_borrow().map(|s| s.core.settings().language.clone()).unwrap_or_default();
    super::lang(&code)
}

/// `pumbo.tabasco.<action>` as a Pumpkin node (`pumbotabasco:<action>`).
pub fn pumpkin_node(node: &str) -> String {
    format!("{PLUGIN}:{}", node.strip_prefix("pumbo.tabasco.").unwrap_or(node))
}

/// A player online by its nick in any case: its UUID and the nick as written.
pub fn online(host: &impl Host, name: &str) -> Option<(Uuid, String)> {
    host.players().into_iter().find(|p| p.name.eq_ignore_ascii_case(name)).map(|p| (p.uuid, p.name))
}

/// Runs a command line (the words after the command name) and gives the reply.
pub fn run(args: &[String], sender: &Sender, state: &RefCell<State>, host: &mut impl Host) -> Text {
    let tree = tree();
    let allowed = |node: &str| (sender.allowed)(&pumpkin_node(node));
    let lang = sender.lang;
    match tree.dispatch(args, allowed) {
        Dispatch::Run { sub, args } => {
            let player = args.first().map_or("", String::as_str);
            match sub.handler {
                Run::Version => {
                    let pie = with(state, host, |s| s.links.pie.seen.clone()).unwrap_or_default();
                    version::reply(lang, &host.version(), &pie)
                }
                Run::Dump => dump::reply(lang, state, host, player),
                Run::Resync => resync::reply(lang, state, host, player),
                Run::Reload => reload::reply(lang, state, host, sender.dir),
                Run::Parse => parse::reply(lang, state, host, sender.player, args),
                Run::Toggle => toggle::reply(sender, state, host, args),
                Run::Cpu => cpu::reply(lang, state, host),
                Run::Pack => pack::reply(lang, state, host, sender.dir),
                Run::Export => export::reply(lang, state, host, sender.dir),
                Run::Import => import::reply(lang, state, host, sender.dir, args.first().map_or("", String::as_str)),
            }
        }
        Dispatch::Help { page } => {
            let help = Help::from_commands(NAME, style::BRAND, &tree, lang);
            if sender.console { help.console(lang, allowed) } else { help.chat(lang, page, allowed) }
        }
        Dispatch::Unknown { name } => style::unknown_subcommand(lang, style::BRAND, &name, &tree.help_line()),
        Dispatch::NoPermission { .. } => style::error(lang, "command-no-permission", &Args::new()),
        Dispatch::Usage { usage } => style::usage(lang, style::BRAND, &usage),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use pumbo_tabasco_core::api::config::Candidate;

    use super::*;

    #[test]
    fn reply_is_in_the_language_of_the_config() {
        let state = RefCell::new(State::default());
        assert_eq!(language(&state).get("parse-answered"), "Every placeholder has an answer.");
        let config = Candidate::from_texts([("config.toml".to_string(), "language = \"pl\"\n".to_string())]);
        state.borrow_mut().core.commit(config).expect("configured");
        assert_eq!(language(&state).get("parse-answered"), "Każdy placeholder ma odpowiedź.");
    }
}

//! `/pumbotabasco` and `/pt`: routing, permissions and the help. One
//! subcommand per file.

pub mod version;

use pumbo_common::command::{Commands, Dispatch, Sub};
use pumbo_common::help::Help;
use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::style;
use pumbo_common::text::Args;

use super::{NAME, PLUGIN};

/// What a subcommand runs.
#[derive(Debug, Clone, Copy)]
pub enum Run {
    Version,
}

/// The sender of a command.
pub struct Sender<'a> {
    pub lang: &'a Lang,
    /// The console gets the help on one page, without colours.
    pub console: bool,
    /// Whether the sender has a Pumpkin permission node (`pumbotabasco:command`).
    pub allowed: &'a dyn Fn(&str) -> bool,
}

/// The subcommands; `/pt` and `/pumbotabasco` share them.
pub fn tree() -> Commands<Run> {
    Commands::new("tabasco")
        .label("/pumbotabasco")
        .short_alias("/pt")
        .with(Sub::new("version", "command", Run::Version).description("version-description"))
}

/// `pumbo.tabasco.<action>` as a Pumpkin node (`pumbotabasco:<action>`).
pub fn pumpkin_node(node: &str) -> String {
    format!("{PLUGIN}:{}", node.strip_prefix("pumbo.tabasco.").unwrap_or(node))
}

/// Runs a command line (the words after the command name) and gives the reply.
pub fn run(args: &[String], sender: &Sender, pumpkin: &str) -> Text {
    let tree = tree();
    let allowed = |node: &str| (sender.allowed)(&pumpkin_node(node));
    let lang = sender.lang;
    match tree.dispatch(args, allowed) {
        Dispatch::Run { sub, .. } => match sub.handler {
            Run::Version => version::reply(lang, pumpkin),
        },
        Dispatch::Help { page } => {
            let help = Help::from_commands(NAME, style::BRAND, &tree, lang);
            if sender.console { help.console(lang, allowed) } else { help.chat(lang, page, allowed) }
        }
        Dispatch::Unknown { name } => style::unknown_subcommand(lang, style::BRAND, &name, &tree.help_line()),
        Dispatch::NoPermission { .. } => style::error(lang, "command-no-permission", &Args::new()),
        Dispatch::Usage { usage } => style::usage(lang, style::BRAND, &usage),
    }
}

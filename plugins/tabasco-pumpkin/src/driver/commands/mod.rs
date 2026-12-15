//! `/tabasco` and its short names: routing, permissions and the help.
//! One subcommand per file.

pub mod cpu;
pub mod dump;
pub mod export;
pub mod import;
pub mod look;
pub mod pack;
pub mod parse;
pub mod reload;
pub mod resync;
pub mod toggle;
pub mod version;

use std::path::Path;

use pumbo_common::command::{Commands, Dispatch, Sub, permission};
use pumbo_common::help::{Entry, Help};
use pumbo_common::id::Uuid;
use pumbo_common::lang::Lang;
use pumbo_common::rich::{Line, Text};
use pumbo_common::style;
use pumbo_common::text::Args;
use tabasco_core::config::types::COMMAND;

use super::host::Host;
use super::state::{Shared, with};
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

/// A word after a subcommand, as the command tree of the server offers it for
/// completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// A part of the screen a player may hide (`toggle::NAMES`).
    What,
    /// A player online.
    Player,
    /// The rest of the line.
    Rest,
}

/// The words after each subcommand, in the order of its usage line.
pub fn slots(run: Run) -> &'static [Slot] {
    match run {
        Run::Dump | Run::Resync => &[Slot::Player],
        Run::Parse => &[Slot::Player, Slot::Rest],
        Run::Toggle => &[Slot::What, Slot::Player],
        Run::Import => &[Slot::Rest],
        Run::Version | Run::Reload | Run::Cpu | Run::Pack | Run::Export => &[],
    }
}

/// The sender of a command.
pub struct Sender<'a> {
    pub lang: &'a Lang,
    /// The console gets the help on one page, without colours.
    pub console: bool,
    /// Whether the sender has a Pumpkin permission node (`tabasco:command`).
    pub allowed: &'a dyn Fn(&str) -> bool,
    /// The data folder of the plugin.
    pub dir: &'a Path,
    /// The player who sent it; `None` for the console.
    pub player: Option<Uuid>,
}

/// The subcommands; `/tabasco` and its short names share them. Usage
/// lines and the help show `alias`, the first short name (`/ui`), or
/// `/tabasco` without one.
pub fn tree(alias: Option<&str>) -> Commands<Run> {
    let root = alias.map_or_else(|| format!("/{COMMAND}"), |a| format!("/{a}"));
    Commands::new(PLUGIN)
        .label(root)
        .with(reload::sub())
        .with(toggle::sub())
        .with(parse::sub())
        .with(dump::sub())
        .with(resync::sub())
        .with(cpu::sub())
        .with(pack::sub())
        .with(export::sub())
        .with(import::sub())
        .with(Sub::new("version", "command", Run::Version).description("version-description"))
}

/// The help: every command in one panel under the root, the flame of the
/// name, the version and the root in the top bar.
fn help(lang: &Lang, tree: &Commands<Run>, sender: &Sender, page: usize, allowed: impl Fn(&str) -> bool) -> Text {
    let ui = look::ui();
    let root = tree.root();
    let mut help = Help::new(NAME, ui.palette.light, tree.help_line())
        .name(look::name())
        .version(env!("CARGO_PKG_VERSION"))
        .root(root.clone())
        .per_page(usize::MAX)
        .tag(ui.tag(), Line::parse("&8> "))
        .whole_descriptions()
        .framed()
        .palette(ui.palette)
        .permission_names(pumpkin_node);
    for sub in tree.subs() {
        let details = if sub.details.is_empty() { String::new() } else { lang.get(sub.details) };
        help.push(
            Entry::new(format!("{root} {}", sub.name), lang.get(sub.description))
                .args(sub.usage)
                .details(details)
                .permission(tree.permission(sub)),
        );
    }
    if sender.console { help.console(lang, allowed) } else { help.chat(lang, page, allowed) }
}

/// The messages in the language of `config.toml`, with the file of the owner
/// (`lang/<code>.toml`) of the running configuration over the built-in ones.
pub fn language(state: &Shared) -> Lang {
    let Ok(s) = state.try_lock() else { return super::lang("en") };
    let code = s.core.settings().language.clone();
    super::lang_with(&code, s.core.running().text(&super::lang_file(&code))).0
}

/// A node of the command tree (`pumbo.<plugin>.<action>`) as a Pumpkin node
/// (`tabasco:<action>`).
pub fn pumpkin_node(node: &str) -> String {
    let tree = permission(PLUGIN, "");
    format!("{PLUGIN}:{}", node.strip_prefix(tree.as_str()).unwrap_or(node))
}

/// A player online by its nick in any case: its UUID and the nick as written.
pub fn online(host: &impl Host, name: &str) -> Option<(Uuid, String)> {
    host.players().into_iter().find(|p| p.name.eq_ignore_ascii_case(name)).map(|p| (p.uuid, p.name))
}

/// The reply when a player argument of a command names nobody online. The
/// server does not hand the plugin the nick that was typed, so the message
/// names none.
pub fn nobody(sender: &Sender) -> Text {
    dressed(sender, (style::error(sender.lang, "player-nobody", &Args::new()), false))
}

/// Runs a command line (the words after the command name) and gives the
/// reply: for staff with the `[UI]` tag, for a player who hides or shows
/// something for himself with a dot (or the server's own `prefix`), for the
/// console as plain text.
pub async fn run(args: &[String], sender: &Sender<'_>, state: &Shared, host: &mut impl Host) -> Text {
    let alias = state.try_lock().ok().and_then(|s| s.aliases.first().cloned());
    let tree = tree(alias.as_deref());
    let allowed = |node: &str| (sender.allowed)(&pumpkin_node(node));
    let lang = sender.lang;
    let light = look::ui().palette.light;
    let (reply, to_player) = match tree.dispatch(args, allowed) {
        Dispatch::Run { sub, args } => {
            let player = args.first().map_or("", String::as_str);
            let reply = match sub.handler {
                Run::Version => {
                    let pie = with(state, host, |s| s.links.pie.seen.clone()).unwrap_or_default();
                    version::reply(lang, &host.version(), &pie)
                }
                Run::Dump => dump::reply(lang, state, host, player),
                Run::Resync => resync::reply(lang, state, host, player),
                Run::Reload => reload::reply(lang, state, host, sender.dir),
                Run::Parse => parse::reply(lang, state, host, sender.player, args).await,
                Run::Toggle => return dressed(sender, toggle::reply(sender, state, host, args)),
                Run::Cpu => cpu::reply(lang, state, host),
                Run::Pack => pack::reply(lang, state, host, sender.dir),
                Run::Export => export::reply(lang, state, host, sender.dir),
                Run::Import => import::reply(lang, state, host, sender.dir, args.first().map_or("", String::as_str)),
            };
            (reply, false)
        }
        Dispatch::Help { page } => (help(lang, &tree, sender, page, allowed), false),
        Dispatch::Unknown { name } => (style::unknown_subcommand(lang, light, &name, &tree.help_line()), false),
        Dispatch::NoPermission { .. } => (style::error(lang, "command-no-permission", &Args::new()), false),
        Dispatch::Usage { usage } => (style::usage(lang, light, &usage), false),
    };
    dressed(sender, (reply, to_player))
}

/// A reply in the look of its kind: `to_player` is a message to the player
/// about himself.
fn dressed(sender: &Sender, (reply, to_player): (Text, bool)) -> Text {
    let (ui, lang) = (look::ui(), sender.lang);
    if sender.console {
        by_line(reply, |t| ui.console(lang, t))
    } else if to_player {
        ui.player(lang, reply)
    } else {
        by_line(reply, |t| ui.admin(lang, t))
    }
}

/// `dress` on a panel as a whole, on other text line by line: such lines come
/// from messages of their own, each with the prefix of the message file.
fn by_line(reply: Text, dress: impl Fn(Text) -> Text) -> Text {
    let panel = reply.lines.first().is_some_and(|l| l.segments.iter().any(|s| s.style.strikethrough));
    if panel {
        return dress(reply);
    }
    Text { lines: reply.lines.into_iter().flat_map(|line| dress(Text { lines: vec![line] }).lines).collect() }
}

#[cfg(test)]
mod tests {

    use tabasco_core::api::config::Candidate;

    use super::*;
    use crate::driver::state::State;
    use crate::testing::FakeHost;
    use crate::testing::block_on;
    use crate::testing::scenario::Stack;

    #[test]
    fn reply_is_in_the_language_of_the_config() {
        let state = Shared::new(State::default());
        assert_eq!(language(&state).get("parse-answered"), "Every placeholder has an answer.");
        let config = Candidate::from_texts([("config.toml".to_string(), "language = \"pl\"\n".to_string())]);
        state.borrow_mut().core.commit(config).expect("configured");
        assert_eq!(language(&state).get("parse-answered"), "Każdy placeholder ma odpowiedź.");
    }

    /// A data folder of its own for a test.
    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("tabasco-lang-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// The plugin as it starts with the files of `dir`.
    fn started(dir: &Path) -> Stack {
        let mut stack = Stack::new();
        crate::driver::lifecycle::start(&stack.state, &mut stack.host, dir);
        stack
    }

    /// `/ui <words>` of the console, or of the player `nick` with every node; the reply as text.
    fn pt(stack: &mut Stack, dir: &Path, nick: Option<&str>, words: &str) -> String {
        let lang = language(&stack.state);
        let sender = Sender {
            lang: &lang,
            console: nick.is_none(),
            allowed: &|_| true,
            dir,
            player: nick.map(FakeHost::uuid_of),
        };
        let args: Vec<String> = words.split_whitespace().map(String::from).collect();
        block_on(run(&args, &sender, &stack.state, &mut stack.host)).plain()
    }

    fn edit(dir: &Path, from: &str, to: &str) {
        let file = dir.join("lang/en.toml");
        let text = std::fs::read_to_string(&file).expect("written on the first start");
        assert!(text.contains(from), "{text}");
        std::fs::write(&file, text.replace(from, to)).expect("written");
    }

    #[test]
    fn owner_text_is_used() {
        let dir = folder("owner");
        let mut stack = started(&dir);
        // The first start writes every message, those every Pumbo plugin shares too.
        for code in ["en", "pl"] {
            let text = std::fs::read_to_string(dir.join(format!("lang/{code}.toml"))).expect("written");
            assert!(text.contains("command-no-permission = ") && text.contains("toggle-console = "), "{text}");
        }
        edit(&dir, "\"Configuration reloaded.\"", "\"Done, boss.\"");
        assert_eq!(pt(&mut stack, &dir, None, "reload"), "Configuration reloaded.");
        assert_eq!(pt(&mut stack, &dir, None, "reload"), "Done, boss.");
        // A broken file changes nothing at a reload, and at a start the last good one is used.
        edit(&dir, "\"Done, boss.\"", "\"Done, boss.");
        let refused = pt(&mut stack, &dir, None, "reload");
        assert!(refused.contains("lang/en.toml"), "{refused}");
        assert_eq!(language(&stack.state).get("command-reloaded"), "Done, boss.");
        let again = started(&dir);
        assert_eq!(language(&again.state).get("command-reloaded"), "Done, boss.");
        let log: Vec<&str> = again.host.log.iter().map(|(_, line)| line.as_str()).collect();
        assert!(log.iter().any(|line| line.contains("started with the last files that worked")), "{log:?}");
    }

    #[test]
    fn new_key_is_merged_in_and_edits_are_kept() {
        let dir = folder("merge");
        let template = crate::driver::lang_templates().into_iter().next().map(|(_, text)| text).unwrap_or_default();
        // The file of an older version: one message changed, one missing, one the plugin no longer has.
        let old: Vec<&str> = template.lines().filter(|line| !line.starts_with("toggle-console")).collect();
        let old =
            old.join("\n").replace("\"Configuration reloaded.\"", "\"Done, boss.\"") + "\nold-message = \"Gone\"\n";
        std::fs::create_dir_all(dir.join("lang")).expect("a folder");
        std::fs::write(dir.join("lang/en.toml"), &old).expect("written");
        let stack = started(&dir);
        let now = std::fs::read_to_string(dir.join("lang/en.toml")).expect("there");
        assert!(now.starts_with(old.trim_end()), "{now}");
        assert!(now.ends_with("toggle-console = \"Name the player: /ui toggle <what> <player>\"\n"), "{now}");
        let lang = language(&stack.state);
        assert_eq!(lang.get("command-reloaded"), "Done, boss.");
        assert_eq!(lang.get("toggle-console"), "Name the player: /ui toggle <what> <player>");
        let log: Vec<&str> = stack.host.log.iter().map(|(_, line)| line.as_str()).collect();
        assert!(log.contains(&"TabascoUI added the new messages toggle-console to lang/en.toml"), "{log:?}");
        assert!(
            log.iter().any(|line| line.starts_with("TabascoUI: lang/en.toml:") && line.contains("old-message")),
            "{log:?}"
        );
        // The next start adds nothing more.
        drop(stack);
        started(&dir);
        assert_eq!(std::fs::read_to_string(dir.join("lang/en.toml")).expect("there"), now);
    }

    #[test]
    fn aliases_change_at_the_next_start() {
        let dir = folder("aliases");
        let mut stack = started(&dir);
        // The top bar of the help: "[UI] ─── TabascoUI 0.1.0-beta · /ui ───".
        let header = |stack: &mut Stack| {
            pt(stack, &dir, Some("Alfa"), "").lines().next().unwrap_or_default().trim_end().to_string()
        };
        assert_eq!(stack.state.borrow().aliases, ["ui"]);
        assert!(header(&mut stack).ends_with(" · /ui"), "{}", header(&mut stack));
        let config = dir.join("config.toml");
        let shipped = std::fs::read_to_string(&config).expect("written on the first start");
        let edited = shipped.replace("aliases = [\"ui\"]", "aliases = [\"tab\", \"Tab\", \"tab\"]");
        assert_ne!(edited, shipped);
        std::fs::write(&config, edited).expect("written");
        // Every reload until the restart says so, and the commands stay.
        let later = "commands.aliases: the new list applies after a server restart; until then: /tabasco /ui";
        let said = |stack: &Stack| stack.host.log.iter().filter(|(_, line)| line.ends_with(later)).count();
        for times in 1..=2 {
            assert_eq!(pt(&mut stack, &dir, None, "reload"), "Reloaded with 3 warnings, see the server log.");
            assert_eq!(said(&stack), times, "{:?}", stack.host.log);
        }
        assert_eq!(stack.state.borrow().aliases, ["ui"]);
        assert!(header(&mut stack).ends_with(" · /ui"));
        // The next start registers the new list, without the names left out.
        let mut again = started(&dir);
        assert_eq!(again.state.borrow().aliases, ["tab"]);
        assert!(header(&mut again).ends_with(" · /tab"), "{}", header(&mut again));
        let log: Vec<&str> = again.host.log.iter().map(|(_, line)| line.as_str()).collect();
        assert!(log.iter().any(|line| line.contains("commands.aliases[1]: 'Tab' is not lowercase")), "{log:?}");
        assert!(log.iter().any(|line| line.contains("commands.aliases[2]: 'tab' is in the list twice")), "{log:?}");
        assert_eq!(said(&again), 0);
        // An empty list leaves /tabasco alone.
        std::fs::write(&config, "[commands]\naliases = []\n").expect("written");
        let mut bare = started(&dir);
        assert!(bare.state.borrow().aliases.is_empty());
        assert!(header(&mut bare).ends_with(" · /tabasco"), "{}", header(&mut bare));
    }

    /// A reply of one line to `/ui` and what a player hides or shows for
    /// himself start with a dot, or with the server's own `prefix`; the prefix
    /// of the older look counts as none.
    #[test]
    fn prefix_stands_before_messages_to_players() {
        let dir = folder("prefix");
        let mut stack = started(&dir);
        stack.host.join("Alfa");
        let unknown = "There is no nope to hide; one of: scoreboard, actionbar";
        assert_eq!(pt(&mut stack, &dir, Some("Alfa"), "toggle nope"), format!("    • {unknown}"));
        assert_eq!(pt(&mut stack, &dir, Some("Alfa"), "toggle scoreboard"), "    • The scoreboard is hidden for Alfa.");
        // The standard prefix of the older look, built from the name the shared look knows.
        let older = format!("prefix = \"{}\"", style::prefix_code(pumbo_common::ui::TABASCO.name, style::BRAND));
        edit(&dir, "prefix = \"\"", &older);
        pt(&mut stack, &dir, None, "reload");
        assert_eq!(
            pt(&mut stack, &dir, Some("Alfa"), "toggle scoreboard"),
            "    • The scoreboard shows for Alfa again."
        );
        edit(&dir, &older, "prefix = \"&#7cc0ffSkyBlock &8» \"");
        pt(&mut stack, &dir, None, "reload");
        assert_eq!(
            pt(&mut stack, &dir, Some("Alfa"), "toggle scoreboard"),
            "SkyBlock » The scoreboard is hidden for Alfa."
        );
        assert_eq!(pt(&mut stack, &dir, Some("Alfa"), "toggle nope"), format!("SkyBlock » {unknown}"));
    }

    #[test]
    fn slots_follow_the_usage_lines() {
        for sub in tree(None).subs() {
            let words = sub.usage.split_whitespace().count();
            assert_eq!(slots(sub.handler).len(), words, "{}: slots and usage {:?} differ", sub.name, sub.usage);
        }
    }

    #[test]
    fn nobody_says_so() {
        let lang = crate::driver::lang("en");
        let dir = Path::new("x");
        let player =
            Sender { lang: &lang, console: false, allowed: &|_| true, dir, player: Some(FakeHost::uuid_of("Alfa")) };
        assert_eq!(nobody(&player).plain(), "    • No player was found.");
        let console = Sender { lang: &lang, console: true, allowed: &|_| true, dir, player: None };
        assert_eq!(nobody(&console).plain(), "No player was found.");
    }
}

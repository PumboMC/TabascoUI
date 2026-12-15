//! `/tabasco` and its short names: registration with Pumpkin and the
//! reply. What a command does is decided in `driver::commands`.

use std::path::Path;

use pumbo_common::rich::{Click, Segment, Text};
use pumbo_common::text::{Color, Named};
use pumpkin_plugin_api::command::{
    Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType,
};
use pumpkin_plugin_api::commands::CommandHandler;
use pumpkin_plugin_api::common::{NamedColor, RgbColor};
use pumpkin_plugin_api::permission::{Permission, PermissionDefault, PermissionLevel};
use pumpkin_plugin_api::text::TextComponent;
use pumpkin_plugin_api::{Context, Server};
use tabasco_core::config::types::COMMAND;

use super::host_wit::{WitHost, uuid};
use super::plugin::STATE;
use crate::driver::commands::{self, Slot};

/// The node of both commands, and the node of `/ui toggle`: every player
/// has them, since every player may hide a part of his own screen.
const NODE: &str = "tabasco:command";
const TOGGLE: &str = "tabasco:toggle";
/// Nodes of subcommands that change or show what players hold, the choice
/// of another player, the time of the plugin and the image pack: operators
/// of level 3 have them.
const ADMIN: [&str; 7] = [
    "tabasco:dump",
    "tabasco:resync",
    "tabasco:reload",
    "tabasco:parse",
    "tabasco:toggle.others",
    "tabasco:cpu",
    "tabasco:pack",
];
/// Nodes of subcommands that write or replace the config files: operators of level 4 have them.
const OWNER: [&str; 2] = ["tabasco:export", "tabasco:import"];

/// Nodes of chat: a mention is for every player; colors, styles and links
/// are given to whom the owner wants.
const CHAT: [(&str, &str, bool); 4] = [
    ("tabasco:chat.mention", "mentions in chat", true),
    ("tabasco:chat.color", "color codes in chat", false),
    ("tabasco:chat.format", "style codes and private use characters in chat", false),
    ("tabasco:chat.link", "clickable links in chat", false),
];

/// A command per name rather than a name and aliases: each root has its own
/// executor, so Pumpkin checks the node for every name. The short names are
/// the ones the start read (`commands.aliases`). `dir` is the data folder of
/// the plugin.
pub async fn register(context: &Context, dir: &str) {
    // A second registration of the node (after `plugin unload` and `plugin
    // load`) is an error in Pumpkin; the node is there either way.
    let everyone = [(NODE, "/tabasco and its short names"), (TOGGLE, "/tabasco toggle")]
        .map(|(n, d)| (n, d, PermissionDefault::Allow));
    let admins = ADMIN.map(|n| (n, n, PermissionDefault::Op(PermissionLevel::Three)));
    let owners = OWNER.map(|n| (n, n, PermissionDefault::Op(PermissionLevel::Four)));
    let chat = CHAT.map(|(n, d, on)| (n, d, if on { PermissionDefault::Allow } else { PermissionDefault::Deny }));
    for (node, description, default) in everyone.into_iter().chain(admins).chain(owners).chain(chat) {
        let _ = context.register_permission(&Permission {
            node: node.into(),
            description: format!("TabascoUI: {description}"),
            default,
            children: vec![],
        });
    }
    let aliases = STATE.try_lock().map(|s| s.aliases.clone()).unwrap_or_default();
    for name in std::iter::once(COMMAND.to_string()).chain(aliases) {
        // A literal for every subcommand and its short names, the words it
        // takes below it, then `help` and a greedy fallback for anything else.
        let mut command = Command::new(&[name], "TabascoUI");
        for sub in commands::tree(None).subs() {
            for literal in std::iter::once(sub.name).chain(sub.aliases.iter().copied()) {
                let node = CommandNode::literal(literal);
                command = command.then(with_slots(&[], Word::Fixed(literal), node, commands::slots(sub.handler), dir));
            }
        }
        let help = CommandNode::literal("help").execute(Pt { path: vec![Word::Fixed("help")], dir: dir.into() });
        command = command.then(help).then(greedy(&[], dir));
        context.register_command(command.execute(Pt { path: Vec::new(), dir: dir.into() }), NODE.into()).await;
    }
}

/// A word the handler reconstructs from the command tree to run the plugin.
#[derive(Debug, Clone, Copy)]
enum Word {
    Fixed(&'static str),
    Player,
    Rest,
}

/// A greedy argument that takes the rest of the line, with `Rest` at the end of `path`.
fn greedy(path: &[Word], dir: &str) -> CommandNode {
    let mut path = path.to_vec();
    path.push(Word::Rest);
    CommandNode::argument("args", &ArgumentType::String(StringType::Greedy)).execute(Pt { path, dir: dir.into() })
}

/// `node` with `word` pushed onto `path`, the `rest` of the slots below it, and
/// its own `execute` so an unfinished command gets the usage of the plugin.
fn with_slots(path: &[Word], word: Word, mut node: CommandNode, rest: &[Slot], dir: &str) -> CommandNode {
    let mut path = path.to_vec();
    path.push(word);
    for child in below(&path, rest, dir) {
        node = node.then(child);
    }
    node.execute(Pt { path, dir: dir.into() })
}

/// The nodes under `path` for `slots`: the first slot as one or more nodes
/// (a greedy fallback among them for `What`), the rest of the slots below each.
fn below(path: &[Word], slots: &[Slot], dir: &str) -> Vec<CommandNode> {
    let Some((slot, rest)) = slots.split_first() else { return Vec::new() };
    match slot {
        Slot::What => {
            let mut nodes = Vec::new();
            for &(name, _) in commands::toggle::NAMES {
                nodes.push(with_slots(path, Word::Fixed(name), CommandNode::literal(name), rest, dir));
            }
            nodes.push(greedy(path, dir));
            nodes
        }
        Slot::Player => {
            let node = CommandNode::argument("player", &ArgumentType::Players);
            vec![with_slots(path, Word::Player, node, rest, dir)]
        }
        Slot::Rest => vec![greedy(path, dir)],
    }
}

struct Pt {
    path: Vec<Word>,
    dir: String,
}

impl CommandHandler for Pt {
    async fn handle(&self, sender: CommandSender, server: Server, args: ConsumedArgs) -> Result<i32, CommandError> {
        // The words of the path, split at the player argument: a selector of
        // several players runs the command once for each, the words after the
        // player kept the same.
        let (mut before, mut after) = (Vec::new(), Vec::new());
        let mut players: Option<Vec<String>> = None;
        for word in &self.path {
            let words = if players.is_some() { &mut after } else { &mut before };
            match word {
                Word::Fixed(s) => words.push((*s).to_string()),
                Word::Rest => {
                    if let Arg::Simple(s) | Arg::Msg(s) = args.get_value("args") {
                        words.extend(s.split_whitespace().map(String::from));
                    }
                }
                Word::Player => match args.get_value("player") {
                    Arg::Players(list) => players = Some(list.iter().map(|p| p.get_name()).collect()),
                    Arg::Simple(s) => words.push(s),
                    _ => {}
                },
            }
        }
        // The nodes are asked before the command runs: a permission check
        // waits for the server, the command decides without waiting.
        let held = held(&sender).await;
        let allowed = |node: &str| held.contains(&node);
        let lang = commands::language(&STATE);
        let player = sender.as_player().map(|p| uuid(&p));
        let dir = Path::new(&self.dir);
        let who = commands::Sender { lang: &lang, console: !sender.is_player(), allowed: &allowed, dir, player };
        let host = &mut WitHost::new(&server);
        match players {
            None => say(&sender, &commands::run(&before, &who, &STATE, host).await),
            Some(list) if list.is_empty() => say(&sender, &commands::nobody(&who)),
            Some(list) => {
                for nick in list {
                    let words: Vec<String> =
                        before.iter().chain(std::iter::once(&nick)).chain(&after).cloned().collect();
                    say(&sender, &commands::run(&words, &who, &STATE, host).await);
                }
            }
        }
        Ok(1)
    }
}

/// The nodes of the command `sender` has: every node a subcommand or the
/// help asks for is one of them.
async fn held(sender: &CommandSender) -> Vec<&'static str> {
    let mut held = Vec::new();
    for node in [NODE, TOGGLE].into_iter().chain(ADMIN).chain(OWNER) {
        if sender.has_permission(node.into()).await {
            held.push(node);
        }
    }
    held
}

/// Sends `text` to the player or the console.
fn say(sender: &CommandSender, text: &Text) {
    if !text.is_empty() {
        match sender.as_player() {
            Some(player) => player.send_system_message(component(text), false),
            None => sender.send_message(TextComponent::text(&text.plain())),
        }
    }
}

/// Rich text as one component: lines joined by line breaks.
fn component(text: &Text) -> TextComponent {
    let mut root = TextComponent::text("");
    for (i, line) in text.lines.iter().enumerate() {
        if i > 0 {
            root = root.add_child(TextComponent::text("\n"));
        }
        for segment in &line.segments {
            root = root.add_child(styled(segment));
        }
    }
    root
}

fn styled(segment: &Segment) -> TextComponent {
    let mut c = TextComponent::text(&segment.text);
    match segment.style.color {
        Some(Color::Named(n)) => c = c.color_named(named(n)),
        Some(Color::Rgb(rgb)) => {
            let [_, r, g, b] = rgb.to_be_bytes();
            c = c.color_rgb(RgbColor { r, g, b });
        }
        None => {}
    }
    let style = segment.style;
    for (on, set) in [
        (style.bold, TextComponent::bold as fn(TextComponent, bool) -> TextComponent),
        (style.italic, TextComponent::italic),
        (style.underlined, TextComponent::underlined),
        (style.strikethrough, TextComponent::strikethrough),
        (style.obfuscated, TextComponent::obfuscated),
    ] {
        if on {
            c = set(c, true);
        }
    }
    match &segment.click {
        Some(Click::Suggest(s)) => c = c.click_suggest_command(s),
        Some(Click::Run(s)) => c = c.click_run_command(s),
        Some(Click::Copy(s)) => c = c.click_copy_to_clipboard(s),
        Some(Click::Url(s)) => c = c.click_open_url(s),
        None => {}
    }
    if let Some(hover) = &segment.hover {
        c = c.hover_show_text(component(hover));
    }
    c
}

fn named(n: Named) -> NamedColor {
    match n {
        Named::Black => NamedColor::Black,
        Named::DarkBlue => NamedColor::DarkBlue,
        Named::DarkGreen => NamedColor::DarkGreen,
        Named::DarkAqua => NamedColor::DarkAqua,
        Named::DarkRed => NamedColor::DarkRed,
        Named::DarkPurple => NamedColor::DarkPurple,
        Named::Gold => NamedColor::Gold,
        Named::Gray => NamedColor::Gray,
        Named::DarkGray => NamedColor::DarkGray,
        Named::Blue => NamedColor::Blue,
        Named::Green => NamedColor::Green,
        Named::Aqua => NamedColor::Aqua,
        Named::Red => NamedColor::Red,
        Named::LightPurple => NamedColor::LightPurple,
        Named::Yellow => NamedColor::Yellow,
        Named::White => NamedColor::White,
    }
}

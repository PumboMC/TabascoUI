//! `/pumbotabasco` and its short names: registration with Pumpkin and the
//! reply. What a command does is decided in `driver::commands`.

use pumbo_common::rich::{Click, Segment, Text};
use pumbo_common::text::{Color, Named};
use pumbo_tabasco_core::config::types::COMMAND;
use pumpkin_plugin_api::command::{
    Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs, StringType,
};
use pumpkin_plugin_api::commands::CommandHandler;
use pumpkin_plugin_api::common::{NamedColor, RgbColor};
use pumpkin_plugin_api::permission::{Permission, PermissionDefault, PermissionLevel};
use pumpkin_plugin_api::text::TextComponent;
use pumpkin_plugin_api::{Context, Server};

use super::host_wit::WitHost;
use super::plugin::STATE;
use crate::driver::commands;

/// The node of both commands, and the node of `/pt toggle`: every player
/// has them, since every player may hide a part of his own screen.
const NODE: &str = "pumbotabasco:command";
const TOGGLE: &str = "pumbotabasco:toggle";
/// Nodes of subcommands that change or show what players hold, the choice
/// of another player, the time of the plugin and the image pack: operators
/// of level 3 have them.
const ADMIN: [&str; 7] = [
    "pumbotabasco:dump",
    "pumbotabasco:resync",
    "pumbotabasco:reload",
    "pumbotabasco:parse",
    "pumbotabasco:toggle.others",
    "pumbotabasco:cpu",
    "pumbotabasco:pack",
];
/// Nodes of subcommands that write or replace the config files: operators of level 4 have them.
const OWNER: [&str; 2] = ["pumbotabasco:export", "pumbotabasco:import"];

/// Nodes of chat: a mention is for every player; colors, styles and links
/// are given to whom the owner wants.
const CHAT: [(&str, &str, bool); 4] = [
    ("pumbotabasco:chat.mention", "mentions in chat", true),
    ("pumbotabasco:chat.color", "color codes in chat", false),
    ("pumbotabasco:chat.format", "style codes and private use characters in chat", false),
    ("pumbotabasco:chat.link", "clickable links in chat", false),
];

/// A command per name rather than a name and aliases: each root has its own
/// executor, so Pumpkin checks the node for every name. The short names are
/// the ones the start read (`commands.aliases`). `dir` is the data folder of
/// the plugin.
pub fn register(context: &Context, dir: &str) {
    // A second registration of the node (after `plugin unload` and `plugin
    // load`) is an error in Pumpkin; the node is there either way.
    let everyone = [(NODE, "/pumbotabasco and its short names"), (TOGGLE, "/pumbotabasco toggle")]
        .map(|(n, d)| (n, d, PermissionDefault::Allow));
    let admins = ADMIN.map(|n| (n, n, PermissionDefault::Op(PermissionLevel::Three)));
    let owners = OWNER.map(|n| (n, n, PermissionDefault::Op(PermissionLevel::Four)));
    let chat = CHAT.map(|(n, d, on)| (n, d, if on { PermissionDefault::Allow } else { PermissionDefault::Deny }));
    for (node, description, default) in everyone.into_iter().chain(admins).chain(owners).chain(chat) {
        let _ = context.register_permission(&Permission {
            node: node.into(),
            description: format!("PumboTabasco: {description}"),
            default,
            children: vec![],
        });
    }
    let aliases = STATE.with(|state| state.try_borrow().map(|s| s.aliases.clone()).unwrap_or_default());
    for name in std::iter::once(COMMAND.to_string()).chain(aliases) {
        let command = Command::new(&[name], "PumboTabasco")
            .then(
                CommandNode::argument("args", &ArgumentType::String(StringType::Greedy))
                    .execute(Pt { args: true, dir: dir.into() }),
            )
            .execute(Pt { args: false, dir: dir.into() });
        context.register_command(command, NODE);
    }
}

struct Pt {
    args: bool,
    dir: String,
}

impl CommandHandler for Pt {
    fn handle(&self, sender: CommandSender, server: Server, args: ConsumedArgs) -> Result<i32, CommandError> {
        let line = match self.args.then(|| args.get_value("args")) {
            Some(Arg::Simple(s) | Arg::Msg(s)) => s,
            _ => String::new(),
        };
        let words: Vec<String> = line.split_whitespace().map(String::from).collect();
        let allowed = |node: &str| sender.has_permission(&server, node);
        let dir = std::path::Path::new(&self.dir);
        let player = sender.as_player().map(|p| super::host_wit::uuid(&p));
        let reply = STATE.with(|state| {
            let lang = commands::language(state);
            let who = commands::Sender { lang: &lang, console: !sender.is_player(), allowed: &allowed, dir, player };
            commands::run(&words, &who, state, &mut WitHost::new(&server))
        });
        if !reply.is_empty() {
            match sender.as_player() {
                Some(player) => player.send_system_message(component(&reply), false),
                None => sender.send_message(TextComponent::text(&reply.plain())),
            }
        }
        Ok(1)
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

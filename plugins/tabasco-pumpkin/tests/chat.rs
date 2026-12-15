//! What TabascoUI shows on Pumpkin, kept in `tests/snapshots/chat.txt`: the
//! replies to `/ui` for staff and for a player, and the console. A screen
//! starts with `== <screen> <who>: <command>`; every chat message is one line
//! of its JSON text component, and the console gets its plain text indented.
//! `PUMBO_SNAPSHOT_WRITE=1` writes the file anew.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pumbo_common::rich::{self, Text};
use tabasco_pumpkin::driver::commands::{self, Sender};
use tabasco_pumpkin::driver::lifecycle;
use tabasco_pumpkin::testing::scenario::Stack;
use tabasco_pumpkin::testing::{FakeHost, block_on};

/// A name as long as Minecraft allows.
const LONG: &str = "Maximilian_Kowal";

/// What a player has by default: `/ui` and his own toggle.
const PLAYER: &[&str] = &["tabasco:command", "tabasco:toggle"];

/// Who sends a command.
#[derive(Clone, Copy)]
enum Who<'a> {
    Console,
    /// A player with every node.
    Staff(&'a str),
    /// A player with the nodes of [`PLAYER`].
    Player(&'a str),
}

#[derive(Default)]
struct Snapshot(String);

impl Snapshot {
    fn screen(&mut self, screen: &str, who: &str, what: &str) {
        writeln!(self.0, "\n== {screen} {who}: {what}").unwrap();
    }

    /// A chat message; every line of a panel and of a message to a player
    /// fits the chat (320 px). Other lines for staff may wrap.
    fn chat(&mut self, t: &Text) {
        let first = t.lines.first();
        let panel = first.is_some_and(|l| l.segments.iter().any(|s| s.style.strikethrough));
        let to_player = first.is_some_and(|l| !l.plain().starts_with("[UI] "));
        if panel || to_player {
            for line in &t.lines {
                assert!(line.width() <= rich::CHAT_WIDTH, "{} px: {}", line.width(), line.plain());
            }
        }
        writeln!(self.0, "{}", rich::json(t)).unwrap();
    }

    fn console(&mut self, t: &Text) {
        for line in t.plain().lines() {
            writeln!(self.0, "  {line}").unwrap();
        }
    }
}

/// A data folder of its own, empty.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tabasco-chat-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The plugin as it starts with the files of `dir`, Steve and Alex online.
fn started(dir: &Path) -> Stack {
    let mut stack = Stack::new();
    lifecycle::start(&stack.state, &mut stack.host, dir);
    stack.host.join("Steve");
    stack.host.join("Alex");
    stack.calm();
    stack
}

/// Changes `from` to `to` in the file `name` of the data folder.
fn edit(dir: &Path, name: &str, from: &str, to: &str) {
    let file = dir.join(name);
    let text = std::fs::read_to_string(&file).expect("written on the first start");
    assert!(text.contains(from), "{text}");
    std::fs::write(&file, text.replace(from, to)).expect("written");
}

/// `/ui reload` from the console, not written down.
fn reload(stack: &mut Stack, dir: &Path) {
    let lang = commands::language(&stack.state);
    let sender = Sender { lang: &lang, console: true, allowed: &|_| true, dir, player: None };
    block_on(commands::run(&["reload".to_string()], &sender, &stack.state, &mut stack.host));
}

/// `/ui <words>` of `who` in the language `code`, written under `screen`.
fn ui(s: &mut Snapshot, stack: &mut Stack, dir: &Path, code: &str, (screen, who, words): (&str, Who, &str)) {
    let lang = commands::language(&stack.state);
    let (label, nick) = match who {
        Who::Console => ("console", None),
        Who::Staff(nick) => ("staff", Some(nick)),
        Who::Player(nick) => ("player", Some(nick)),
    };
    let allowed = |node: &str| !matches!(who, Who::Player(_)) || PLAYER.contains(&node);
    let sender =
        Sender { lang: &lang, console: nick.is_none(), allowed: &allowed, dir, player: nick.map(FakeHost::uuid_of) };
    let args: Vec<String> = words.split_whitespace().map(String::from).collect();
    let reply = block_on(commands::run(&args, &sender, &stack.state, &mut stack.host));
    let command = if nick.is_none() { format!("ui {words}") } else { format!("/ui {words}") };
    s.screen(screen, &format!("{label} ({code})"), command.trim_end());
    if nick.is_none() { s.console(&reply) } else { s.chat(&reply) }
}

/// The replies to staff and to a player in `code`, and the console.
fn replies(s: &mut Snapshot, code: &str) {
    let dir = folder(code);
    let mut stack = started(&dir);
    if code != "en" {
        edit(&dir, "config.toml", "language = \"en\"", &format!("language = \"{code}\""));
        reload(&mut stack, &dir);
    }
    let steve = Who::Staff("Steve");
    let alex = Who::Player("Alex");
    let steps = [
        ("help", steve, "help"),
        ("help", alex, "help"),
        ("panel", steve, "dump Alex"),
        ("done", steve, "reload"),
        ("panel", steve, "cpu"),
        ("panel", steve, "version"),
        ("done", steve, "resync Alex"),
        ("preview", steve, "parse Alex Hello %player_name%"),
        ("done", steve, "pack"),
        ("error", steve, "import nope"),
        ("usage", steve, "dump"),
        ("error", steve, "dump Nobody"),
        ("unknown", steve, "nope"),
        ("denied", alex, "reload"),
        ("message", alex, "toggle scoreboard"),
        ("message", alex, "toggle scoreboard"),
        ("error", alex, "toggle nope"),
        ("done", steve, "toggle actionbar Alex"),
        ("usage", Who::Console, "toggle scoreboard"),
        ("help", Who::Console, "help"),
        ("panel", Who::Console, "cpu"),
    ];
    for step in steps {
        ui(s, &mut stack, &dir, code, step);
    }
    // a message to a player with a name of 16 characters still fits
    stack.host.join(LONG);
    ui(s, &mut stack, &dir, code, ("long-name", Who::Player(LONG), "toggle scoreboard"));
    ui(s, &mut stack, &dir, code, ("long-name", Who::Player(LONG), "toggle scoreboard"));
    // a reload with warnings (the short names change after a restart)
    edit(&dir, "config.toml", "aliases = [\"ui\"]", "aliases = [\"tab\"]");
    ui(s, &mut stack, &dir, code, ("warnings", steve, "reload"));
    ui(s, &mut stack, &dir, code, ("warnings", Who::Console, "reload"));
    // a broken file is refused
    edit(&dir, "config.toml", "aliases = [\"tab\"]", "aliases = [\"tab\"");
    ui(s, &mut stack, &dir, code, ("refused", steve, "reload"));
}

/// The server's own prefix in front of what a player sees, and an empty one.
fn own_prefix(s: &mut Snapshot) {
    let dir = folder("prefix");
    let mut stack = started(&dir);
    edit(&dir, "lang/en.toml", "prefix = \"\"", "prefix = \"&#7cc0ffSkyBlock &8» \"");
    reload(&mut stack, &dir);
    ui(s, &mut stack, &dir, "en", ("prefix", Who::Player("Alex"), "toggle scoreboard"));
    ui(s, &mut stack, &dir, "en", ("prefix", Who::Staff("Steve"), "resync Alex"));
    edit(&dir, "lang/en.toml", "prefix = \"&#7cc0ffSkyBlock &8» \"", "prefix = \"\"");
    reload(&mut stack, &dir);
    ui(s, &mut stack, &dir, "en", ("no-prefix", Who::Player("Alex"), "toggle scoreboard"));
    ui(s, &mut stack, &dir, "en", ("no-prefix", Who::Staff("Steve"), "resync Alex"));
}

#[test]
fn chat_screens() {
    let mut s = Snapshot::default();
    s.0.push_str("TabascoUI on Pumpkin: chat screens. Written by tests/chat.rs (PUMBO_SNAPSHOT_WRITE=1).\n");
    for code in ["en", "pl"] {
        replies(&mut s, code);
    }
    own_prefix(&mut s);
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/chat.txt");
    if std::env::var_os("PUMBO_SNAPSHOT_WRITE").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &s.0).unwrap();
        return;
    }
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    if old != s.0 {
        let first = old.lines().zip(s.0.lines()).position(|(a, b)| a != b).unwrap_or(0);
        panic!(
            "tests/snapshots/chat.txt differs from line {} on (PUMBO_SNAPSHOT_WRITE=1 writes it anew):\n- {}\n+ {}",
            first + 1,
            old.lines().nth(first).unwrap_or(""),
            s.0.lines().nth(first).unwrap_or("")
        );
    }
}

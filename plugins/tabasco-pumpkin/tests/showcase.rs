//! The showcase in `examples/` as three players see it, kept in
//! `tests/snapshots/showcase.txt`: an owner with a crown and a nick color, a
//! VIP in the nether and a player in his first minute, at 0, 80, 720, 900,
//! 2880 and 4000 ms. Each moment holds the names in the list, then for each
//! player the header, the footer, the scoreboard and the name tags; a chat
//! line of each player ends the file. A run of characters starts with its
//! look in brackets: the color, `b` bold, `i` italic, `u` underlined, `s`
//! struck through, `k` obfuscated, `@font`, and the click, the hover and the
//! shift-click text of chat. An image shows as `<img:name>`, after the click,
//! the hover and the shift-click text it has. `PUMBO_SNAPSHOT_WRITE=1`
//! writes the file anew.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pumbo_common::id::Uuid;
use pumbo_text::{ClickEvent, Component, Content, HoverEvent, Style};
use tabasco_core::api::config::Candidate;
use tabasco_core::api::{Caps, Edition, GameMode, Player, PlayerEvent, PlayerId, Step, Text, ValueReply, ValueRequest};
use tabasco_core::engine::Core;
use tabasco_core::view::Op;
use tabasco_core::{modules, pack};
use tabasco_pumpkin::driver::files;

const MOMENTS: [u64; 6] = [0, 80, 720, 900, 2880, 4000];

/// A player of the picture and what the sources answer for him.
struct Who {
    nick: &'static str,
    world: &'static str,
    group: &'static str,
    rank: &'static str,
    weight: &'static str,
    prefix: &'static str,
    meta: &'static [(&'static str, &'static str)],
    ping: &'static str,
    online: &'static str,
    seconds: &'static str,
    health: &'static str,
    staff: bool,
}

const PLAYERS: [Who; 3] = [
    Who {
        nick: "Owner",
        world: "overworld",
        group: "owner",
        rank: "Owner",
        weight: "100",
        prefix: "<img:owner> ",
        meta: &[("crown", "yes"), ("namecolor", "&#3FD0FF&l")],
        ping: "40",
        online: "4m 12s",
        seconds: "252",
        health: "20",
        staff: true,
    },
    Who {
        nick: "Vip",
        world: "the_nether",
        group: "vip",
        rank: "VIP",
        weight: "40",
        prefix: "<img:vip> ",
        meta: &[],
        ping: "120",
        online: "3h 4m",
        seconds: "11040",
        health: "6",
        staff: false,
    },
    Who {
        nick: "Newbie",
        world: "overworld",
        group: "default",
        rank: "Player",
        weight: "1",
        prefix: "<img:player> ",
        meta: &[],
        ping: "250",
        online: "42s",
        seconds: "42",
        health: "14",
        staff: false,
    },
];

/// The answer of PumboPerms, of PumpkinPIE and of the plugin itself to `r`.
fn answer(core: &Core, r: &ValueRequest) -> ValueReply {
    let nick = r.player.and_then(|id| core.roster().get(id)).map(|p| p.name.clone()).unwrap_or_default();
    let who = PLAYERS.iter().find(|w| w.nick == nick);
    let (name, arg) = (r.placeholder.name.as_str(), r.placeholder.arg.as_deref());
    let global = match name {
        "tabasco_online" | "server_online" => Some("3"),
        "tabasco_max_players" | "server_max_players" => Some("100"),
        "tabasco_uptime" => Some("2h 5m"),
        "tabasco_tps" => Some("20.0"),
        "tabasco_mspt" => Some("12.3"),
        _ => None,
    };
    if let Some(value) = global {
        return ValueReply::Value(value.into());
    }
    let Some(who) = who else { return ValueReply::Unresolved };
    let value = match name {
        "has-permission" | "has-right" => {
            if who.staff {
                "true"
            } else {
                "false"
            }
        }
        "pumboperms_group" | "pumboperms_primary_group" | "pumboperms_groups" => who.group,
        "pumboperms_rank" => who.rank,
        "pumboperms_weight" => who.weight,
        "pumboperms_prefix" => who.prefix,
        "pumboperms_suffix" => "",
        "pumboperms_meta" => match who.meta.iter().find(|(key, _)| Some(*key) == arg) {
            Some((_, value)) => value,
            None => return ValueReply::Unresolved,
        },
        "tabasco_world" => who.world,
        "tabasco_world_online" => {
            if who.world == "overworld" {
                "2"
            } else {
                "1"
            }
        }
        "tabasco_ping" | "player_ping" => who.ping,
        "tabasco_time_online" => who.online,
        "tabasco_time_online_seconds" => who.seconds,
        "tabasco_health" | "player_health" => who.health,
        "tabasco_name" | "player_name" => who.nick,
        _ => return ValueReply::Unresolved,
    };
    ValueReply::Value(value.into())
}

/// What the clients hold: names in the list by nick, and by the nick of the
/// player who sees it his header and footer, his board and his name tags.
#[derive(Default)]
struct Screens {
    names: BTreeMap<String, Option<Text>>,
    header: BTreeMap<String, (Text, Text)>,
    board: BTreeMap<String, (Option<Text>, BTreeMap<u8, Text>)>,
    tags: BTreeMap<String, BTreeMap<String, (Text, Text)>>,
}

impl Screens {
    fn apply(&mut self, core: &Core, ops: Vec<Op>) {
        let nick = |id: PlayerId| core.roster().get(id).map(|p| p.name.clone()).unwrap_or_default();
        for op in ops {
            match op {
                Op::TabName { target, name } => {
                    self.names.insert(nick(target), name);
                }
                Op::HeaderFooter { viewer, header, footer } => {
                    self.header.insert(nick(viewer), (header, footer));
                }
                Op::ScoreboardOpen { viewer, title, .. } => {
                    self.board.insert(nick(viewer), (Some(title), BTreeMap::new()));
                }
                Op::ScoreboardTitle { viewer, title, .. } => {
                    self.board.entry(nick(viewer)).or_default().0 = Some(title);
                }
                Op::ScoreboardLine { viewer, line, text, .. } => {
                    self.board.entry(nick(viewer)).or_default().1.insert(line, text);
                }
                Op::ScoreboardResize { viewer, keep, .. } => {
                    if let Some((_, lines)) = self.board.get_mut(&nick(viewer)) {
                        lines.retain(|line, _| *line < keep);
                    }
                }
                Op::ScoreboardClose { viewer, .. } => {
                    self.board.remove(&nick(viewer));
                }
                Op::TeamCreate { viewer, tag, members, .. } | Op::TeamUpdate { viewer, tag, members, .. } => {
                    let tags = self.tags.entry(nick(viewer)).or_default();
                    for member in members {
                        tags.insert(member, (tag.prefix.clone(), tag.suffix.clone()));
                    }
                }
                _ => {}
            }
        }
    }
}

/// The look of a run of characters, as the picture writes it; an image has
/// only its click, its hover and its shift-click text.
fn look(style: &Style, images: &BTreeMap<char, String>, at: char) -> String {
    let mut out = String::new();
    if !images.contains_key(&at) {
        out = style.color.map_or("-".to_string(), |c| format!("{:06x}", c.rgb()));
        let flags = [
            (style.bold, 'b'),
            (style.italic, 'i'),
            (style.underlined, 'u'),
            (style.strikethrough, 's'),
            (style.obfuscated, 'k'),
        ];
        out.extend(flags.iter().filter(|(on, _)| *on == Some(true)).map(|(_, flag)| *flag));
        if let Some(font) = &style.font {
            write!(out, " @{}", font.trim_start_matches("minecraft:")).unwrap();
        }
    }
    match &style.click_event {
        Some(ClickEvent::RunCommand(c)) => write!(out, " run {c}").unwrap(),
        Some(ClickEvent::SuggestCommand(c)) => write!(out, " suggest {c}").unwrap(),
        Some(ClickEvent::CopyToClipboard(c)) => write!(out, " copy {c}").unwrap(),
        Some(ClickEvent::OpenUrl(c)) => write!(out, " url {c}").unwrap(),
        Some(other) => write!(out, " click {other:?}").unwrap(),
        None => {}
    }
    if let Some(HoverEvent::ShowText(text)) = &style.hover_event {
        write!(out, " hover {{{}}}", picture(text, images)).unwrap();
    }
    if let Some(insert) = &style.insertion {
        write!(out, " insert {insert}").unwrap();
    }
    out.trim_start().to_string()
}

/// A component as runs of characters, each after its look.
fn picture(component: &Component, images: &BTreeMap<char, String>) -> String {
    fn walk(c: &Component, around: &Style, images: &BTreeMap<char, String>, last: &mut String, out: &mut String) {
        let style = around.merged_with(&c.style);
        if let Content::Text(text) = &c.content {
            for at in text.chars() {
                let now = look(&style, images, at);
                if let Some(image) = images.get(&at) {
                    if !now.is_empty() {
                        write!(out, "[{now}]").unwrap();
                    }
                    write!(out, "<img:{image}>").unwrap();
                    last.clear();
                } else if at == '\n' {
                    out.push_str(" / ");
                    last.clear();
                } else {
                    if *last != now {
                        write!(out, "[{now}]").unwrap();
                        *last = now;
                    }
                    out.push(at);
                }
            }
        }
        for child in &c.extra {
            walk(child, &style, images, last, out);
        }
    }
    let mut out = String::new();
    walk(component, &Style::default(), images, &mut String::new(), &mut out);
    out
}

/// The files of the showcase with an address of the pack, so images show.
fn showcase() -> (Candidate, BTreeMap<char, String>) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/showcase");
    let (files, unreadable) = files::candidate(&dir, files::SHIPPED);
    assert!(unreadable.is_empty(), "{unreadable:?}");
    let texts: Vec<(String, String)> = files
        .names()
        .map(|name| {
            let text = files.text(name).unwrap_or_default();
            let text = if name == "config.toml" {
                text.replace("url = \"\"", "url = \"https://example.com/pack.zip\"")
            } else {
                text.to_string()
            };
            (name.to_string(), text)
        })
        .collect();
    let images = files.images().clone();
    let (glyphs, _) = pack::assign(&BTreeMap::new(), images.iter().map(String::as_str));
    let names = glyphs.into_iter().map(|(name, glyph)| (glyph, name)).collect();
    (Candidate::from_texts(texts).with_images(images), names)
}

/// Steps at `now_ms` until the core is idle, every question answered.
fn run(core: &mut Core, screens: &mut Screens, now_ms: u64) {
    loop {
        match core.step(now_ms, u32::MAX, true) {
            Step::Fetch { ticket, requests } => {
                let replies = requests.iter().map(|r| answer(core, r)).collect();
                core.values(ticket, replies, 0);
            }
            Step::Apply(ops) => screens.apply(core, ops),
            Step::Idle => break,
        }
    }
}

fn draw() -> String {
    let (candidate, images) = showcase();
    let mut core = Core::new(Caps::pumpkin(), modules::all());
    core.commit(candidate).expect("the showcase has no error");
    let mut screens = Screens::default();
    for (i, who) in PLAYERS.iter().enumerate() {
        let player = Player {
            uuid: Uuid(i as u128 + 1),
            name: who.nick.into(),
            edition: Edition::Java,
            world: format!("minecraft:{}", who.world),
            game_mode: GameMode::Survival,
        };
        core.event(PlayerEvent::Join(player));
    }
    let mut out =
        String::from("The showcase as three players see it. Written by tests/showcase.rs (PUMBO_SNAPSHOT_WRITE=1).\n");
    let shown = |text: &Text| picture(text.component(), &images);
    for now_ms in MOMENTS {
        run(&mut core, &mut screens, now_ms);
        writeln!(out, "\n== {now_ms} ms").unwrap();
        for (nick, name) in &screens.names {
            writeln!(out, "list {nick}: {}", name.as_ref().map_or_else(|| "(the plain nick)".into(), shown)).unwrap();
        }
        for who in &PLAYERS {
            let nick = who.nick;
            if let Some((header, footer)) = screens.header.get(nick) {
                writeln!(out, "{nick} header: {}", shown(header)).unwrap();
                writeln!(out, "{nick} footer: {}", shown(footer)).unwrap();
            }
            if let Some((title, lines)) = screens.board.get(nick) {
                writeln!(out, "{nick} board: {}", title.as_ref().map(shown).unwrap_or_default()).unwrap();
                for line in lines.values() {
                    writeln!(out, "    {}", shown(line)).unwrap();
                }
            }
            for (member, (prefix, suffix)) in screens.tags.get(nick).into_iter().flatten() {
                writeln!(out, "{nick} sees the tag of {member}: {} | {}", shown(prefix), shown(suffix)).unwrap();
            }
        }
    }
    let last = MOMENTS[MOMENTS.len() - 1];
    writeln!(out, "\n== chat at {last} ms").unwrap();
    for (i, who) in PLAYERS.iter().enumerate() {
        let id = core.roster().id_of(Uuid(i as u128 + 1)).expect("online");
        let lines = core.chat(id, "hi", last).expect("a chat line");
        writeln!(out, "{}: {}", who.nick, shown(&lines.line)).unwrap();
    }
    out
}

#[test]
fn showcase_picture() {
    let drawn = draw();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/snapshots/showcase.txt");
    if std::env::var_os("PUMBO_SNAPSHOT_WRITE").is_some() {
        std::fs::write(&path, &drawn).unwrap();
        return;
    }
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    if old != drawn {
        let first = old.lines().zip(drawn.lines()).position(|(a, b)| a != b).unwrap_or(0);
        panic!(
            "tests/snapshots/showcase.txt differs from line {} on (PUMBO_SNAPSHOT_WRITE=1 writes it anew):\n- {}\n+ {}",
            first + 1,
            old.lines().nth(first).unwrap_or(""),
            drawn.lines().nth(first).unwrap_or("")
        );
    }
}

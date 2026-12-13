//! `chat`: the lines of chat. A message goes out in the format of its sender,
//! the first one whose `when` holds for him, with his values in it, as one
//! line for every receiver. A format is
//! watched for every player before he writes, so a message never waits for a
//! value; a message whose format is not ready is left to the server.

mod config;
mod format;
mod mention;
mod message;
mod parts;

use std::collections::BTreeMap;

use serde_json::Value;

pub use self::config::{ChatConfig, Format, Mentions, Part};
use self::message::Rights;
use crate::api::config::{Problem, read_tree, schema_of};
use crate::api::{Module, ModuleIn, ModuleOut, PlayerChange, PlayerId, STILL, Scope, SlotId, Text};

const FILE: &str = "chat.toml";
/// The slot of the choice of a format; format `f` renders in slot `f + 1`.
const WHEN: SlotId = 0;

#[derive(Debug, Default)]
pub struct Chat {
    /// Off until a configuration comes, and while its feature is off.
    on: bool,
    config: ChatConfig,
    /// The nick of every player online.
    players: BTreeMap<PlayerId, String>,
    /// Rendered formats, by slot and sender.
    texts: BTreeMap<(SlotId, PlayerId), Text>,
    /// The format chosen, for everyone or for a sender; `None` when none holds.
    chosen: BTreeMap<Scope, Option<usize>>,
}

fn read(section: &Value) -> Result<(ChatConfig, Vec<Problem>), Vec<Problem>> {
    read_tree::<ChatConfig>(FILE, section)
}

fn slot(format: usize) -> SlotId {
    SlotId::try_from(format).unwrap_or(SlotId::MAX).saturating_add(1)
}

/// The key of format `i` as one line: its `format`, or its `parts`.
fn key(i: usize, format: &Format) -> String {
    if format.parts.is_empty() { format!("formats[{i}].format") } else { format!("formats[{i}].parts") }
}

impl Module for Chat {
    fn file(&self) -> Option<&'static str> {
        Some(FILE)
    }

    fn schema(&self) -> Value {
        schema_of::<ChatConfig>()
    }

    /// The formats, each as one line, and the look of links, checked like any text.
    fn templates(&self, section: &Value) -> Vec<(String, String)> {
        let Ok((config, _)) = read(section) else { return Vec::new() };
        let formats = config.formats.iter().enumerate().map(|(i, f)| (key(i, f), f.line()));
        formats.chain([("link-style".to_string(), config.link_style)]).collect()
    }

    fn when(&self, section: &Value) -> Vec<(String, String)> {
        let Ok((config, _)) = read(section) else { return Vec::new() };
        config.formats.into_iter().enumerate().map(|(i, f)| (format!("formats[{i}].when"), f.when)).collect()
    }

    /// A line stays in chat as it was sent: every animation in it shows its rest text.
    fn still_below_ms(&self, _key: &str) -> u64 {
        STILL
    }

    /// Colors, styles, links and mentions of a message need a node of the sender.
    fn rights(&self) -> Vec<String> {
        let nodes = [message::COLOR, message::FORMAT, message::LINK, mention::NODE];
        if self.on { nodes.map(String::from).to_vec() } else { Vec::new() }
    }

    fn check(&self, section: &Value) -> Vec<Problem> {
        let (config, mut problems) = match read(section) {
            Ok(read) => read,
            Err(problems) => return problems,
        };
        for (i, f) in config.formats.iter().enumerate() {
            problems.extend(parts::problems(i, f));
            if !format::shows_message(&f.line()) {
                let message = "a format without {message} shows no message".to_string();
                problems.push(Problem { file: FILE.into(), key: key(i, f), message, line: None, warning: true });
            }
        }
        problems
    }

    fn handle(&mut self, message: &ModuleIn, out: &mut Vec<ModuleOut>) {
        match message {
            ModuleIn::Configure(section) => self.configure(section, out),
            ModuleIn::Player(change) => self.player(change, out),
            ModuleIn::Rendered { .. } | ModuleIn::Chosen { .. } | ModuleIn::Chat { .. } if !self.on => {}
            ModuleIn::Rendered { slot, scope: Scope::Target(id), text } => {
                self.texts.insert((*slot, *id), text.clone());
            }
            ModuleIn::Rendered { .. } => {}
            ModuleIn::Chosen { scope, index, .. } => {
                self.chosen.insert(*scope, *index);
            }
            ModuleIn::Chat { from, message, rights } => self.chat(*from, message, rights, out),
        }
    }
}

impl Chat {
    /// A new configuration: everything is stated again, since the core starts
    /// the new state empty. `null` turns the module off.
    fn configure(&mut self, section: &Value, out: &mut Vec<ModuleOut>) {
        if self.on {
            out.push(ModuleOut::Unwatch { slot: WHEN, scope: Scope::Global });
            for id in self.players.keys() {
                self.unwatch(*id, out);
            }
        }
        self.texts.clear();
        self.chosen.clear();
        self.on = !section.is_null();
        if !self.on {
            return;
        }
        self.config = read(section).map(|(config, _)| config).unwrap_or_default();
        if !self.config.formats.is_empty() {
            let when = self.config.formats.iter().map(|f| f.when.clone()).collect();
            out.push(ModuleOut::Choose { slot: WHEN, when, scope: Scope::Global });
        }
        for id in self.players.keys() {
            self.watch(*id, out);
        }
    }

    /// Players are followed while the module is off too.
    fn player(&mut self, change: &PlayerChange, out: &mut Vec<ModuleOut>) {
        match change {
            PlayerChange::Joined { id, player } => {
                self.players.insert(*id, player.name.clone());
                if self.on {
                    self.watch(*id, out);
                }
            }
            PlayerChange::Left(id) => {
                self.players.remove(id);
                self.texts.retain(|(_, sender), _| sender != id);
                self.chosen.remove(&Scope::Viewer(*id));
                if self.on {
                    self.unwatch(*id, out);
                }
            }
            PlayerChange::World { .. } | PlayerChange::GameMode { .. } => {}
        }
    }

    /// Watches every format for `id`, with his nick in `{name}`.
    fn watch(&self, id: PlayerId, out: &mut Vec<ModuleOut>) {
        let Some(nick) = self.players.get(&id) else { return };
        for (i, f) in self.config.formats.iter().enumerate() {
            let (template, args, scope) = (f.line(), format::args(nick), Scope::Target(id));
            out.push(ModuleOut::Watch { slot: slot(i), template, scope, args, quiet: false, still_below_ms: STILL });
        }
    }

    fn unwatch(&self, id: PlayerId, out: &mut Vec<ModuleOut>) {
        let slots = (0..self.config.formats.len()).map(slot);
        out.extend(slots.map(|slot| ModuleOut::Unwatch { slot, scope: Scope::Target(id) }));
    }

    /// The line of a message for everyone, and the own line of every player
    /// it mentions: his mention in `highlight`, every other in `others`.
    fn chat(&self, from: PlayerId, message: &str, rights: &[String], out: &mut Vec<ModuleOut>) {
        let held = Rights::of(rights);
        let Some(format) = self.format_of(from) else { return };
        let look = message::look(&self.config.link_style);
        let Mentions { highlight, others, .. } = &self.config.mentions;
        let on = rights.iter().any(|r| r == mention::NODE) && !highlight.is_empty();
        let mentioned = if on { mention::mentioned(message, &self.players, from) } else { Vec::new() };
        // `others` empty gives the mention as written, in the color of the message.
        let line_for = |viewer: Option<PlayerId>| {
            let nick = |id: &PlayerId| self.players.get(id).map(String::as_str);
            let markup = message::markup(message, &held, &look, |word| {
                let own = viewer.as_ref().and_then(nick).and_then(|n| mention::highlight(word, n, highlight));
                own.or_else(|| mentioned.iter().find_map(|id| mention::highlight(word, nick(id)?, others)))
            });
            format::line(format, &markup)
        };
        let Some(line) = line_for(None) else { return };
        let own = mentioned.iter().filter_map(|id| Some((*id, line_for(Some(*id))?))).collect();
        out.push(ModuleOut::Deliver { line, highlight_for: own });
    }

    /// The rendered format of `sender`; `None` while it or the choice waits
    /// for values, or when no format holds for him.
    fn format_of(&self, sender: PlayerId) -> Option<&Text> {
        let own = self.chosen.get(&Scope::Viewer(sender));
        let chosen = (*own.or_else(|| self.chosen.get(&Scope::Global))?)?;
        self.texts.get(&(slot(chosen), sender))
    }
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;
    use pumbo_text::{ClickEvent, Color, Component, HoverEvent, NamedColor};

    use super::*;
    use crate::api::config::Candidate;
    use crate::api::values::Placeholder;
    use crate::api::{Caps, Edition, GameMode, Player, PlayerEvent, PlayerId, Text, ValueReply};
    use crate::engine::Core;
    use crate::view::Op;

    /// The chat module alone, with chat on.
    pub(super) fn core(chat: &str, conditions: &str) -> Core {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Chat::default())]);
        let files =
            [("chat.toml", chat), ("conditions.toml", conditions), ("config.toml", "[features]\nchat = true\n")];
        core.commit(Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())))).expect("good files");
        core
    }

    pub(super) fn join(core: &mut Core, name: &str) -> PlayerId {
        let uuid = Uuid(u128::from(name.bytes().fold(7_u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(b)))));
        core.event(PlayerEvent::Join(Player {
            uuid,
            name: name.into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        }));
        core.step(0, 0, true);
        core.roster().id_of(uuid).expect("online")
    }

    /// Answers the questions of `now_ms` with `value(nick, placeholder)`;
    /// unresolved without one.
    pub(super) fn answer(core: &mut Core, now_ms: u64, value: impl Fn(&str, &Placeholder) -> Option<String>) {
        core.step(now_ms, 0, true);
        while let Some((ticket, requests)) = core.fetch(now_ms, u32::MAX, true) {
            let replies = requests
                .iter()
                .map(|r| {
                    let nick = r.player.and_then(|p| core.roster().get(p)).map(|p| p.name.clone()).unwrap_or_default();
                    value(&nick, &r.placeholder).map_or(ValueReply::Unresolved, ValueReply::Value)
                })
                .collect();
            core.values(ticket, replies, 0);
        }
    }

    /// What every player online gets when `from` writes `message`, by nick.
    pub(super) fn say(core: &mut Core, from: PlayerId, message: &str) -> Vec<(String, Text)> {
        let everyone: Vec<PlayerId> = core.roster().iter().map(|(id, _)| id).collect();
        let Some(lines) = core.chat(from, message, 0) else { return Vec::new() };
        let ops = core.chat_ops(&lines, &everyone);
        let nick = |id: PlayerId| core.roster().get(id).map(|p| p.name.clone()).unwrap_or_default();
        ops.into_iter()
            .filter_map(|op| match op {
                Op::Message { viewer, text } => Some((nick(viewer), text)),
                _ => None,
            })
            .collect()
    }

    /// The one line every receiver gets.
    fn line(core: &mut Core, from: PlayerId, message: &str) -> String {
        let lines = say(core, from, message);
        let texts: Vec<String> = lines.iter().map(|(_, text)| text.plain()).collect();
        assert!(texts.windows(2).all(|w| w[0] == w[1]), "{texts:?}");
        texts.first().cloned().unwrap_or_default()
    }

    #[test]
    fn first_matching_format_wins() {
        let chat = "[[formats]]\nwhen = \"vip\"\nformat = \"[V] {name}: {message}\"\n\n[[formats]]\nformat = \"{name}: {message}\"\n";
        let mut core = core(chat, "[vip]\nconditions = [\"%x_rank% = vip\"]\n");
        let alfa = join(&mut core, "Alfa");
        let beta = join(&mut core, "Beta");
        // Before the values come, no format holds: the message is left to the server.
        assert_eq!(say(&mut core, alfa, "early"), Vec::new());
        let rank = |nick: &str| if nick == "Alfa" { "vip" } else { "member" };
        answer(&mut core, 0, |nick, _| Some(rank(nick).into()));
        assert_eq!(line(&mut core, alfa, "hi"), "[V] Alfa: hi");
        assert_eq!(line(&mut core, beta, "hi"), "Beta: hi");
        // A new rank chooses again.
        answer(&mut core, 2_000, |_, _| Some("vip".into()));
        assert_eq!(line(&mut core, beta, "hi"), "[V] Beta: hi");
    }

    #[test]
    fn name_and_message_fill_their_slots() {
        let mut core = core("[[formats]]\nformat = \"{prefix}{name} » {message}\"\n", "");
        let alfa = join(&mut core, "Alfa");
        join(&mut core, "Beta");
        // A value never moves the message.
        answer(&mut core, 0, |_, p| (p.name == "pumboperms_prefix").then(|| "&c[A]\u{0} ".into()));
        let message = "<red>hi</red> &c{name} %x_rank% \\ <click:run_command:'/op Alfa'>x";
        let lines = say(&mut core, alfa, message);
        assert_eq!(lines.len(), 2, "{lines:?}");
        for (_, text) in &lines {
            assert_eq!(text.plain(), format!("[A] Alfa » {message}"));
            let tail = text.component().extra.iter().filter(|c| c.plain_text().contains("hi")).collect::<Vec<_>>();
            assert!(tail.iter().all(|c| c.style.color.is_none() && c.style.click_event.is_none()), "{tail:?}");
        }
    }

    /// The child of a component whose own text holds `text`.
    pub(super) fn part<'a>(c: &'a Component, text: &str) -> Option<&'a Component> {
        let own = matches!(&c.content, pumbo_text::Content::Text(t) if t.contains(text));
        if own { Some(c) } else { c.extra.iter().find_map(|child| part(child, text)) }
    }

    #[test]
    fn hover_and_click_come_from_the_format() {
        let format = "<hover:show_text:'<gray>Rank: {prefix}'><click:suggest_command:'/msg {name} '>{name}</click></hover>: {message}";
        let mut core = core(&format!("[[formats]]\nformat = \"{format}\"\n"), "");
        let alfa = join(&mut core, "Alfa");
        answer(&mut core, 0, |_, p| (p.name == "pumboperms_prefix").then(|| "&c[Admin]".into()));
        let lines = say(&mut core, alfa, "hello");
        let [(_, text)] = lines.as_slice() else { panic!("one receiver: {lines:?}") };
        assert_eq!(text.plain(), "Alfa: hello");
        let name = part(text.component(), "Alfa").expect("the name");
        assert_eq!(name.style.click_event, Some(ClickEvent::SuggestCommand("/msg Alfa ".into())));
        let Some(HoverEvent::ShowText(hover)) = &name.style.hover_event else { panic!("no hover: {name:?}") };
        assert_eq!(hover.plain_text(), "Rank: [Admin]");
        let message = part(text.component(), "hello").expect("the message");
        assert_eq!((&message.style.click_event, &message.style.hover_event), (&None, &None));
    }

    #[test]
    fn color_codes_need_their_node() {
        let mut core = core("[[formats]]\nformat = \"{name}: {message}\"\n", "");
        let alfa = join(&mut core, "Alfa");
        let beta = join(&mut core, "Beta");
        // The server says whether a player holds a node: Alfa holds the colors, Beta nothing.
        answer(&mut core, 0, |nick, p| {
            let node = crate::values::permission_node(p)?;
            Some((nick == "Alfa" && node == "tabasco:chat.color").to_string())
        });
        let red =
            |t: &Text| t.component().extra.iter().any(|c| c.style.color == Some(pumbo_text::Color::Rgb(0xFF5555)));
        let lines = say(&mut core, alfa, "&cred &lbold");
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines.iter().all(|(_, t)| t.plain() == "Alfa: red &lbold" && red(t)), "{lines:?}");
        let lines = say(&mut core, beta, "&cred &lbold");
        assert!(lines.iter().all(|(_, t)| t.plain() == "Beta: &cred &lbold" && !red(t)), "{lines:?}");
    }

    /// Alfa, Beta, Gamma and Gamma2 with the shipped highlight and `table` in
    /// `chat.toml`; Alfa holds `rights`.
    fn mentions(table: &str, rights: &'static [&'static str]) -> (Core, [PlayerId; 4]) {
        let mut core = core(&format!("{table}[[formats]]\nformat = \"{{name}}: {{message}}\"\n"), "");
        let ids = ["Alfa", "Beta", "Gamma", "Gamma2"].map(|nick| join(&mut core, nick));
        answer(&mut core, 0, |nick, p| {
            let node = crate::values::permission_node(p)?;
            Some((nick == "Alfa" && rights.contains(&node)).to_string())
        });
        (core, ids)
    }

    fn yellow(t: &Text) -> Vec<String> {
        colored(t, 0xFFFF55)
    }

    /// The texts of `t` in the color `rgb`.
    fn colored(t: &Text, rgb: u32) -> Vec<String> {
        fn walk(c: &Component, rgb: u32, out: &mut Vec<String>) {
            if c.style.color == Some(pumbo_text::Color::Rgb(rgb)) {
                out.push(c.plain_text());
            }
            c.extra.iter().for_each(|child| walk(child, rgb, out));
        }
        let mut out = Vec::new();
        walk(t.component(), rgb, &mut out);
        out
    }

    #[test]
    fn only_the_mentioned_player_gets_the_highlight() {
        let (mut core, [alfa, ..]) = mentions("", &["tabasco:chat.mention"]);
        let lines = say(&mut core, alfa, "hi @beta, @Gamma2 and @Gam @Alfa");
        assert_eq!(lines.len(), 4, "{lines:?}");
        for (nick, text) in &lines {
            assert_eq!(text.plain(), "Alfa: hi @beta, @Gamma2 and @Gam @Alfa", "{nick}");
            let wanted: &[&str] = match nick.as_str() {
                "Beta" => &["@beta"],
                "Gamma2" => &["@Gamma2"],
                // Gamma is not mentioned by `@Gamma2` or `@Gam`, and a sender never by himself.
                _ => &[],
            };
            assert_eq!(yellow(text), wanted, "{nick}: {text:?}");
        }
    }

    #[test]
    fn mention_needs_its_node() {
        let (mut core, [alfa, ..]) = mentions("", &["tabasco:chat.color"]);
        let lines = say(&mut core, alfa, "hi @Beta");
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(lines.iter().all(|(_, text)| yellow(text).is_empty()), "{lines:?}");
    }

    #[test]
    fn others_see_a_mention_in_a_look_of_their_own() {
        let white = "[mentions]\nothers = \"&f\"\n";
        let (mut core, [alfa, ..]) = mentions(white, &["tabasco:chat.mention"]);
        let lines = say(&mut core, alfa, "hi @beta, @Gamma2 and @Gam @Alfa");
        assert_eq!(lines.len(), 4, "{lines:?}");
        for (nick, text) in &lines {
            // A mentioned player keeps his highlight and sees the other mention as everyone else does.
            let (own, others): (&[&str], &[&str]) = match nick.as_str() {
                "Beta" => (&["@beta"], &["@Gamma2"]),
                "Gamma2" => (&["@Gamma2"], &["@beta"]),
                _ => (&[], &["@beta", "@Gamma2"]),
            };
            assert_eq!(yellow(text), own, "{nick}: {text:?}");
            assert_eq!(colored(text, 0xFFFFFF), others, "{nick}: {text:?}");
        }
        // Without the node of mentions nothing is a mention.
        let (mut core, [alfa, ..]) = mentions(white, &[]);
        let lines = say(&mut core, alfa, "hi @Beta");
        assert!(lines.iter().all(|(_, text)| colored(text, 0xFFFFFF).is_empty()), "{lines:?}");
    }

    #[test]
    fn link_in_a_gray_message_is_white_and_underlined() {
        let link = "https://example.com/a";
        // The shipped look, and one of an admin with a click that stays out: the link opens.
        let looks = [
            ("", NamedColor::White, Some(true), None),
            ("link-style = \"&b&l<click:run_command:'/op'>\"\n", NamedColor::Aqua, None, Some(true)),
        ];
        for (look, color, underlined, bold) in looks {
            let mut core = core(&format!("{look}[[formats]]\nformat = \"{{name}}: &7{{message}}\"\n"), "");
            let alfa = join(&mut core, "Alfa");
            answer(&mut core, 0, |_, p| Some((crate::values::permission_node(p)? == message::LINK).to_string()));
            let lines = say(&mut core, alfa, &format!("see {link} now"));
            let [(_, text)] = lines.as_slice() else { panic!("one receiver: {lines:?}") };
            let style = &part(text.component(), link).expect("the link").style;
            assert_eq!(
                (style.color, style.underlined, style.bold),
                (Some(Color::Named(color)), underlined, bold),
                "{look}"
            );
            assert_eq!(style.click_event, Some(ClickEvent::OpenUrl(link.into())), "{look}");
            let after = &part(text.component(), " now").expect("the text after it").style;
            assert_eq!((after.color, after.underlined), (Some(Color::Named(NamedColor::Gray)), None), "{look}");
        }
    }

    #[test]
    fn shipped_format_shows_the_rank_prefix() {
        let shipped = toml::to_string(&ChatConfig::default()).expect("the defaults as TOML");
        let mut core = core(&shipped, "");
        let alfa = join(&mut core, "Alfa");
        join(&mut core, "Beta");
        answer(&mut core, 0, |nick, p| match (nick, p.name.as_str()) {
            ("Alfa", "pumboperms_prefix") => Some("&c[Admin] ".into()),
            _ => None,
        });
        assert_eq!(line(&mut core, alfa, "hi"), "[Admin] Alfa » hi");
        // Without PumboPerms the slots are empty and nothing waits.
        let beta = core.roster().iter().find(|(_, p)| p.name == "Beta").map(|(id, _)| id).expect("Beta");
        assert_eq!(line(&mut core, beta, "hi"), "Beta » hi");
    }

    #[test]
    fn chat_line_shows_the_rest_text() {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Chat::default())]);
        let files = [
            ("chat.toml", "[[formats]]\nformat = \"%animation:wave% {name}: {message}\"\n"),
            ("animations.toml", "[wave]\ninterval-ms = 300\nframes = [\"A\", \"B\", \"C\"]\nrest = \"X\"\n"),
            ("config.toml", "[features]\nchat = true\n"),
        ];
        core.commit(Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())))).expect("good files");
        let alfa = join(&mut core, "Alfa");
        core.serve(u32::MAX);
        let renders = core.render_count();
        for now_ms in [0, 350, 700] {
            core.step(now_ms, 0, true);
            core.serve(u32::MAX);
            assert_eq!(line(&mut core, alfa, "hi"), "X Alfa: hi", "{now_ms}");
        }
        assert_eq!(core.render_count(), renders, "a new frame renders no format");
    }

    #[test]
    fn chat_line_keeps_a_gradient_still() {
        let format = "[[formats]]\nformat = \"<gradient:#ff0000:#0000ff:flow=2s>{name}</gradient>: {message}\"\n";
        let mut core = core(format, "");
        let alfa = join(&mut core, "Alfa");
        core.serve(u32::MAX);
        let renders = core.render_count();
        for now_ms in [0, 200, 2_000] {
            core.step(now_ms, 0, true);
            core.serve(u32::MAX);
            let lines = say(&mut core, alfa, "hi");
            let [(_, text)] = lines.as_slice() else { panic!("one line: {lines:?}") };
            let colors = crate::text::gradient::tests::colors(text);
            let name: Vec<Option<u32>> = colors.iter().take(4).map(|(_, rgb, _)| *rgb).collect();
            assert_eq!(name.first(), Some(&Some(0xFF0000)), "the gradient as written at {now_ms}: {text:?}");
            assert_eq!(name.last(), Some(&Some(0x0000FF)), "{now_ms}");
        }
        assert_eq!(core.render_count(), renders, "a step of the gradient renders no format");
    }
}

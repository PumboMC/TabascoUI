//! A model of what a vanilla 26.3 client holds, and of the packets after which
//! it drops the connection. The rules come from the client classes named at
//! each one; the rules of text are written here again, apart from
//! `pumbo_tabasco_core::text::rules`, so the two check each other.

use std::collections::{BTreeMap, BTreeSet};

use pumbo_common::id::Uuid;
use pumbo_text::{ClickEvent, Component, Content, HoverEvent};

/// Texts of a team as the packet carries them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Look {
    pub prefix: Component,
    pub suffix: Component,
    pub display_name: Component,
}

/// A packet of the play phase, as far as the plugin causes it.
#[derive(Debug, Clone, PartialEq)]
pub enum Packet {
    TeamCreate { team: String, look: Look, members: Vec<String> },
    TeamRemove { team: String },
    TeamUpdate { team: String, look: Look },
    TeamJoin { team: String, members: Vec<String> },
    TeamLeave { team: String, members: Vec<String> },
    ObjectiveCreate { objective: String, title: Component },
    ObjectiveRemove { objective: String },
    ObjectiveUpdate { objective: String, title: Component },
    DisplaySidebar { objective: Option<String> },
    ScoreSet { entry: String, objective: String, value: i32 },
    ScoreReset { entry: String, objective: String },
    BarAdd { bar: u64, title: Component, progress: f32 },
    BarRemove { bar: u64 },
    BarProgress { bar: u64, progress: f32 },
    BarTitle { bar: u64, title: Component },
    BarStyle { bar: u64 },
    HeaderFooter { header: Component, footer: Component },
    InfoAdd { player: Uuid, name: String },
    InfoRemove { players: Vec<Uuid> },
    InfoName { player: Uuid, name: Option<Component> },
    InfoOrder { player: Uuid, order: i32 },
    InfoLatency { player: Uuid, ms: i32 },
    SystemChat { text: Component },
    ActionBar { text: Component },
}

/// An entry of the player list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Entry {
    pub name: String,
    pub display: Option<Component>,
    pub order: i32,
    pub latency: i32,
}

/// What one client holds.
#[derive(Debug, Clone, Default)]
pub struct ClientModel {
    teams: BTreeMap<String, (Look, BTreeSet<String>)>,
    team_of: BTreeMap<String, String>,
    pub objectives: BTreeMap<String, Component>,
    pub sidebar: Option<String>,
    pub scores: BTreeMap<(String, String), i32>,
    pub bars: BTreeMap<u64, (Component, f32)>,
    pub header: Component,
    pub footer: Component,
    pub entries: BTreeMap<Uuid, Entry>,
    pub chat: Vec<Component>,
    pub action_bar: Option<Component>,
    /// Packets after which a vanilla client drops the connection, and why.
    pub broken: Vec<String>,
}

impl ClientModel {
    pub fn team_of(&self, entry: &str) -> Option<&str> {
        self.team_of.get(entry).map(String::as_str)
    }

    pub fn members(&self, team: &str) -> Vec<String> {
        self.teams.get(team).map(|(_, m)| m.iter().cloned().collect()).unwrap_or_default()
    }

    pub fn team_look(&self, team: &str) -> Option<&Look> {
        self.teams.get(team).map(|(look, _)| look)
    }

    pub fn team_names(&self) -> Vec<String> {
        self.teams.keys().cloned().collect()
    }

    pub fn apply(&mut self, packet: &Packet) {
        for text in texts(packet) {
            if let Err(why) = text_ok(text, 0) {
                self.broken.push(format!("{why} in {packet:?}"));
                return;
            }
        }
        match packet {
            // `ClientPacketListener.handleSetPlayerTeamPacket`: creating a team that
            // exists only warns; any other action on an unknown team is ignored.
            Packet::TeamCreate { team, look, members } => {
                self.teams.entry(team.clone()).or_default().0 = look.clone();
                self.join(team, members);
            }
            Packet::TeamRemove { team } => {
                if let Some((_, members)) = self.teams.remove(team) {
                    for m in members {
                        self.team_of.remove(&m);
                    }
                }
            }
            Packet::TeamUpdate { team, look } => {
                if let Some((old, _)) = self.teams.get_mut(team) {
                    *old = look.clone();
                }
            }
            Packet::TeamJoin { team, members } => self.join(team, members),
            // `Scoreboard.removePlayerFromTeam`: an entry that is not in this team
            // throws `IllegalStateException`.
            Packet::TeamLeave { team, members } => {
                if !self.teams.contains_key(team) {
                    return;
                }
                for m in members {
                    if self.team_of.get(m) != Some(team) {
                        self.broken.push(format!("{m} is not in {team}: {packet:?}"));
                        return;
                    }
                    self.team_of.remove(m);
                    if let Some((_, set)) = self.teams.get_mut(team) {
                        set.remove(m);
                    }
                }
            }
            // `Scoreboard.addObjective`: a name in use throws.
            Packet::ObjectiveCreate { objective, title } => {
                if self.objectives.insert(objective.clone(), title.clone()).is_some() {
                    self.broken.push(format!("objective {objective} exists: {packet:?}"));
                }
            }
            Packet::ObjectiveRemove { objective } => {
                if self.objectives.remove(objective).is_some() {
                    self.scores.retain(|(_, o), _| o != objective);
                    if self.sidebar.as_ref() == Some(objective) {
                        self.sidebar = None;
                    }
                }
            }
            Packet::ObjectiveUpdate { objective, title } => {
                if let Some(old) = self.objectives.get_mut(objective) {
                    *old = title.clone();
                }
            }
            Packet::DisplaySidebar { objective } => {
                self.sidebar = objective.clone().filter(|o| self.objectives.contains_key(o));
            }
            Packet::ScoreSet { entry, objective, value } => {
                if self.objectives.contains_key(objective) {
                    self.scores.insert((entry.clone(), objective.clone()), *value);
                }
            }
            Packet::ScoreReset { entry, objective } => {
                self.scores.remove(&(entry.clone(), objective.clone()));
            }
            // `BossHealthOverlay`: an update of a bar the client does not know
            // dereferences null.
            Packet::BarAdd { bar, title, progress } => {
                self.bars.insert(*bar, (title.clone(), *progress));
            }
            Packet::BarRemove { bar } => {
                self.bars.remove(bar);
            }
            Packet::BarProgress { bar, .. } | Packet::BarTitle { bar, .. } | Packet::BarStyle { bar } => {
                match self.bars.get_mut(bar) {
                    None => self.broken.push(format!("unknown bar: {packet:?}")),
                    Some(known) => match packet {
                        Packet::BarProgress { progress, .. } => known.1 = *progress,
                        Packet::BarTitle { title, .. } => known.0 = title.clone(),
                        _ => {}
                    },
                }
            }
            Packet::HeaderFooter { header, footer } => {
                self.header = header.clone();
                self.footer = footer.clone();
            }
            // `handlePlayerInfoUpdate`: an update of an unknown entry is ignored.
            Packet::InfoAdd { player, name } => {
                self.entries.entry(*player).or_insert_with(|| Entry { name: name.clone(), ..Entry::default() });
            }
            Packet::InfoRemove { players } => {
                for p in players {
                    self.entries.remove(p);
                }
            }
            Packet::InfoName { player, name } => {
                if let Some(e) = self.entries.get_mut(player) {
                    e.display = name.clone();
                }
            }
            Packet::InfoOrder { player, order } => {
                if let Some(e) = self.entries.get_mut(player) {
                    e.order = *order;
                }
            }
            Packet::InfoLatency { player, ms } => {
                if let Some(e) = self.entries.get_mut(player) {
                    e.latency = *ms;
                }
            }
            Packet::SystemChat { text } => self.chat.push(text.clone()),
            Packet::ActionBar { text } => self.action_bar = Some(text.clone()),
        }
    }

    /// `Scoreboard.addPlayerToTeam`: an entry in another team moves without a word.
    fn join(&mut self, team: &str, members: &[String]) {
        if !self.teams.contains_key(team) {
            return;
        }
        for m in members {
            if let Some(old) = self.team_of.insert(m.clone(), team.to_string())
                && let Some((_, set)) = self.teams.get_mut(&old)
            {
                set.remove(m);
            }
            if let Some((_, set)) = self.teams.get_mut(team) {
                set.insert(m.clone());
            }
        }
    }
}

fn texts(packet: &Packet) -> Vec<&Component> {
    match packet {
        Packet::TeamCreate { look, .. } | Packet::TeamUpdate { look, .. } => {
            vec![&look.prefix, &look.suffix, &look.display_name]
        }
        Packet::ObjectiveCreate { title, .. }
        | Packet::ObjectiveUpdate { title, .. }
        | Packet::BarAdd { title, .. }
        | Packet::BarTitle { title, .. } => vec![title],
        Packet::HeaderFooter { header, footer } => vec![header, footer],
        Packet::InfoName { name: Some(name), .. } => vec![name],
        Packet::SystemChat { text } | Packet::ActionBar { text } => vec![text],
        _ => vec![],
    }
}

/// Depth of NBT the client reads (`NbtAccounter`).
const MAX_NBT_DEPTH: usize = 512;

/// The codecs of a text component (`ComponentSerialization`).
fn text_ok(c: &Component, depth: usize) -> Result<(), String> {
    if depth > MAX_NBT_DEPTH {
        return Err("text nested too deep".into());
    }
    if !matches!(c.content, Content::Text(_)) {
        return Err("content the plugin never sends".into());
    }
    match &c.style.click_event {
        None | Some(ClickEvent::CopyToClipboard(_)) => {}
        // `ExtraCodecs.UNTRUSTED_URI`.
        Some(ClickEvent::OpenUrl(link)) if untrusted_uri(link) => {}
        // `ExtraCodecs.CHAT_STRING`, `StringUtil.isAllowedChatCharacter`.
        Some(ClickEvent::RunCommand(command) | ClickEvent::SuggestCommand(command))
            if command.encode_utf16().all(|u| u != 167 && u >= 32 && u != 127) => {}
        // `ExtraCodecs.POSITIVE_INT`.
        Some(ClickEvent::ChangePage(page)) if *page >= 1 => {}
        // `ClickEvent.Action.OPEN_FILE` has `allowFromServer = false`; the
        // plugin sends no other action.
        Some(other) => return Err(format!("click event refused: {other:?}")),
    }
    // `FontDescription.Resource`: `Identifier.CODEC`.
    if let Some(font) = &c.style.font
        && !identifier(font)
    {
        return Err(format!("font is no identifier: {font:?}"));
    }
    match &c.style.hover_event {
        None => {}
        Some(HoverEvent::ShowText(t)) => text_ok(t, depth + 1)?,
        Some(other) => return Err(format!("hover event the plugin never sends: {other:?}")),
    }
    c.extra.iter().try_for_each(|child| text_ok(child, depth + 1))
}

/// `Identifier.tryParse`: `[a-z0-9_.-]` before the first colon (or
/// `minecraft`), `[a-z0-9_.-/]` after it.
fn identifier(text: &str) -> bool {
    let (namespace, path) = text.split_once(':').unwrap_or(("minecraft", text));
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.' | '-');
    namespace.chars().all(plain) && path.chars().all(|c| plain(c) || c == '/')
}

/// `Util.parseAndValidateUntrustedUri`: `new java.net.URI(link)` succeeds and
/// the scheme is http or https. The grammar follows `java.net.URI.Parser`.
pub fn untrusted_uri(link: &str) -> bool {
    let s: Vec<char> = link.chars().collect();
    let n = s.len();
    // A scheme is the text before the first `:` that comes before `/`, `?`, `#`.
    let Some(colon) = s.iter().position(|c| matches!(c, ':' | '/' | '?' | '#')).filter(|&i| s.get(i) == Some(&':'))
    else {
        return false;
    };
    let scheme: String = s.get(..colon).unwrap_or_default().iter().collect();
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        return false;
    }
    let after = colon + 1;
    let p = if s.get(after) == Some(&'/') {
        match hierarchical(&s, after) {
            Some(p) => p,
            None => return false,
        }
    } else {
        // Opaque: `https:x`.
        let q = find(&s, after, n, "#");
        if q <= after || check(&s, after, q, URIC) != Some(true) {
            return false;
        }
        q
    };
    if s.get(p) == Some(&'#') {
        return check(&s, p + 1, n, URIC) == Some(true);
    }
    p == n
}

/// Masks of `java.net.URI`: ASCII letters and digits are in every one used
/// with [`scan`], the rest is listed; each also takes `%hh` and visible
/// characters outside ASCII.
const URIC: &str = ";/?:@&=+$,[]-_.!~*'()";
const PATH: &str = "-_.!~*'():@&=+$,;/";
const REG_NAME: &str = "-_.!~*'()$,;:@&=+";
const USERINFO: &str = "-_.!~*'();:&=+$,";

fn find(s: &[char], from: usize, to: usize, stop: &str) -> usize {
    (from..to).find(|&i| s.get(i).is_some_and(|c| stop.contains(*c))).unwrap_or(to)
}

/// `Parser.scan` with a mask that takes escapes: the end of the run of allowed
/// characters; `None` for a `%` without two hex digits (Java throws there).
fn scan(s: &[char], from: usize, to: usize, extra: &str) -> Option<usize> {
    let mut p = from;
    while p < to {
        let Some(&c) = s.get(p) else { break };
        if c.is_ascii_alphanumeric() || extra.contains(c) {
            p += 1;
        } else if c == '%' {
            let hex = |i: usize| s.get(i).is_some_and(char::is_ascii_hexdigit);
            if p + 3 <= to && hex(p + 1) && hex(p + 2) {
                p += 3;
            } else {
                return None;
            }
        } else if u32::from(c) > 128 && !c.is_whitespace() && !c.is_control() {
            p += 1;
        } else {
            break;
        }
    }
    Some(p)
}

fn check(s: &[char], from: usize, to: usize, extra: &str) -> Option<bool> {
    scan(s, from, to, extra).map(|p| p == to)
}

/// `Parser.parseHierarchical` from the first `/`: the index after the query.
fn hierarchical(s: &[char], start: usize) -> Option<usize> {
    let n = s.len();
    let mut p = start;
    if s.get(p) == Some(&'/') && s.get(p + 1) == Some(&'/') {
        p += 2;
        let q = find(s, p, n, "/?#");
        if q > p {
            if !authority(s, p, q)? {
                return None;
            }
            p = q;
        } else if q >= n {
            return None;
        }
    }
    let q = find(s, p, n, "?#");
    if !check(s, p, q, PATH)? {
        return None;
    }
    p = q;
    if s.get(p) == Some(&'?') {
        let q = find(s, p + 1, n, "#");
        if !check(s, p + 1, q, URIC)? {
            return None;
        }
        p = q;
    }
    Some(p)
}

/// `Parser.parseAuthority`: a registry name, or a server with an IPv6 host.
fn authority(s: &[char], from: usize, to: usize) -> Option<bool> {
    let registry = check(s, from, to, REG_NAME)?;
    let brackets = (from..to).any(|i| matches!(s.get(i), Some('[' | ']')));
    if registry || !brackets {
        return Some(registry);
    }
    let server = check(s, from, to, "-_.!~*'();:&=+$,@[]")?;
    Some(server && ipv6_server(s, from, to))
}

/// `Parser.parseServer` for `[userinfo@][ipv6][:port]`.
fn ipv6_server(s: &[char], from: usize, to: usize) -> bool {
    let mut p = from;
    let at = find(s, p, to, "@");
    if at < to {
        if check(s, p, at, USERINFO) != Some(true) {
            return false;
        }
        p = at + 1;
    }
    if s.get(p) != Some(&'[') {
        return false;
    }
    let close = find(s, p + 1, to, "]");
    if close >= to {
        return false;
    }
    let host: String = s.get(p + 1..close).unwrap_or_default().iter().collect();
    if !ipv6(&host) {
        return false;
    }
    p = close + 1;
    if s.get(p) == Some(&':') {
        p += 1;
        while s.get(p).is_some_and(char::is_ascii_digit) && p < to {
            p += 1;
        }
    }
    p == to
}

/// Hex groups of an IPv6 address, at most one `::`.
fn ipv6(host: &str) -> bool {
    let halves: Vec<&str> = host.split("::").collect();
    let group = |g: &str| (1..=4).contains(&g.len()) && g.chars().all(|c| c.is_ascii_hexdigit());
    let count = |half: &str| {
        if half.is_empty() { Some(0) } else { half.split(':').all(group).then(|| half.split(':').count()) }
    };
    match halves.as_slice() {
        [all] => count(all) == Some(8),
        [a, b] => matches!((count(a), count(b)), (Some(x), Some(y)) if x + y <= 7),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use pumbo_tabasco_core::api::Text;
    use pumbo_text::Component;

    use super::*;

    fn look() -> Look {
        Look { prefix: Component::text("[A] "), suffix: Component::default(), display_name: Component::text("tb") }
    }

    fn team(name: &str, members: &[&str]) -> Packet {
        Packet::TeamCreate { team: name.into(), look: look(), members: members.iter().map(|m| m.to_string()).collect() }
    }

    fn chat(markup: &str) -> Packet {
        Packet::SystemChat { text: pumbo_text::parse_mini(markup) }
    }

    #[test]
    fn removing_a_member_the_client_holds_elsewhere_breaks() {
        let mut client = ClientModel::default();
        client.apply(&team("tb_nalfa", &["Alfa"]));
        client.apply(&team("admins", &["Alfa"]));
        assert!(client.broken.is_empty());
        client.apply(&Packet::TeamLeave { team: "tb_nalfa".into(), members: vec!["Alfa".into()] });
        assert_eq!(client.broken.len(), 1, "{:?}", client.broken);
        // Leaving the team the client has the member in is fine.
        let mut client = ClientModel::default();
        client.apply(&team("tb_nalfa", &["Alfa"]));
        client.apply(&Packet::TeamLeave { team: "tb_nalfa".into(), members: vec!["Alfa".into()] });
        assert!(client.broken.is_empty());
        assert_eq!(client.team_of("Alfa"), None);
    }

    #[test]
    fn second_objective_with_the_same_name_breaks() {
        let mut client = ClientModel::default();
        let create = Packet::ObjectiveCreate { objective: "tb_sb".into(), title: Component::text("x") };
        client.apply(&create);
        client.apply(&Packet::ObjectiveRemove { objective: "nope".into() });
        assert!(client.broken.is_empty());
        client.apply(&create);
        assert_eq!(client.broken.len(), 1);
    }

    #[test]
    fn update_of_an_unknown_bar_breaks() {
        let mut client = ClientModel::default();
        client.apply(&Packet::BarRemove { bar: 7 });
        assert!(client.broken.is_empty());
        client.apply(&Packet::BarAdd { bar: 1, title: Component::text("a"), progress: 0.0 });
        client.apply(&Packet::BarProgress { bar: 1, progress: 0.5 });
        client.apply(&Packet::BarTitle { bar: 1, title: Component::text("b") });
        assert!(client.broken.is_empty());
        for packet in [
            Packet::BarProgress { bar: 2, progress: 0.5 },
            Packet::BarTitle { bar: 2, title: Component::text("b") },
            Packet::BarStyle { bar: 2 },
        ] {
            client.apply(&packet);
        }
        assert_eq!(client.broken.len(), 3);
    }

    #[test]
    fn adding_a_member_moves_it_silently() {
        let mut client = ClientModel::default();
        client.apply(&team("a", &["Alfa"]));
        client.apply(&team("b", &[]));
        client.apply(&Packet::TeamJoin { team: "b".into(), members: vec!["Alfa".into()] });
        client.apply(&team("b", &["Beta"]));
        assert!(client.broken.is_empty());
        assert_eq!(client.team_of("Alfa"), Some("b"));
        assert_eq!(client.members("a"), Vec::<String>::new());
        assert_eq!(client.members("b"), ["Alfa", "Beta"]);
    }

    /// `crates/pumbo-tabasco-core/tests/data/uri-corpus.txt`: links with the
    /// verdict of a real JDK.
    fn corpus() -> Vec<(bool, String)> {
        let unescape = |link: &str| {
            let units: Vec<u16> = link.encode_utf16().collect();
            let mut out = Vec::new();
            let mut i = 0;
            while let Some(&u) = units.get(i) {
                let hex = units.get(i + 2..i + 6).and_then(|h| String::from_utf16(h).ok());
                match hex.and_then(|h| u16::from_str_radix(&h, 16).ok()) {
                    Some(code) if u == u16::from(b'\\') && units.get(i + 1) == Some(&u16::from(b'u')) => {
                        out.push(code);
                        i += 6;
                    }
                    _ => {
                        out.push(u);
                        i += 1;
                    }
                }
            }
            String::from_utf16_lossy(&out)
        };
        include_str!("../../../../crates/pumbo-tabasco-core/tests/data/uri-corpus.txt")
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .map(|(verdict, link)| (verdict == "accept", unescape(link)))
            .collect()
    }

    #[test]
    fn link_that_is_not_http_breaks_the_model() {
        for markup in [
            "<click:open_url:ftp://example.com>x",
            "<click:open_url:'https://example.com/a b'>x",
            "<click:open_file:/etc/passwd>x",
            "<click:change_page:0>x",
            "<click:run_command:'/say §a'>x",
            "<font:'Bad Font'>x",
        ] {
            let mut client = ClientModel::default();
            client.apply(&chat(markup));
            assert_eq!(client.broken.len(), 1, "{markup}");
        }
        let mut client = ClientModel::default();
        client.apply(&chat("<click:open_url:https://example.com>x <font:uniform>y"));
        assert!(client.broken.is_empty(), "{:?}", client.broken);
        // The model judges links like the JDK the client runs on.
        for (java, link) in corpus() {
            assert_eq!(untrusted_uri(&link), java, "{link:?}");
        }
    }

    const PIECES: &[&str] = &[
        "<click:open_url:",
        "<click:open_file:",
        "<click:run_command:",
        "<click:change_page:",
        "<hover:show_text:'",
        "<font:",
        "https://example.com/",
        "http://a.b:80/?q=1#f",
        "minecraft:uniform",
        "'>",
        ">",
        "<",
        "'",
        "\\",
        ":",
        "#",
        "%41",
        "%",
        "§",
        "0",
        "/say hi",
        "</click>",
        "<red>",
        "x",
    ];

    proptest! {
        #[test]
        fn any_text_is_accepted_by_the_client_model(parts in prop::collection::vec(
            prop_oneof![prop::sample::select(PIECES).prop_map(String::from), any::<char>().prop_map(String::from)],
            0..40,
        )) {
            if let Ok(text) = Text::new(&parts.concat()) {
                let mut client = ClientModel::default();
                client.apply(&Packet::SystemChat { text: text.component().clone() });
                prop_assert!(client.broken.is_empty(), "{:?} {:?}", text.markup(), client.broken);
            }
        }
    }
}

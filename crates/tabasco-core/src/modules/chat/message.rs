//! What a player may write (`ARCHITEKTURA` §3.3). A message is text; only
//! the rights of the sender make more of it: `chat.color` lets color codes
//! work, `chat.format` the codes of styles and the characters of the private
//! use areas, `chat.link` makes links clickable. Tags are text for everyone.
//! What a vanilla client refuses to send (the section sign, control
//! characters) goes.

use pumbo_common::text::{self as codes, Style};
use pumbo_text::template::escape_mini;

use crate::api::Text;
use crate::api::text::{link_ok, private_use, to_tags};

pub const COLOR: &str = "pumbotabasco:chat.color";
pub const FORMAT: &str = "pumbotabasco:chat.format";
pub const LINK: &str = "pumbotabasco:chat.link";

/// What the sender of a message may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rights {
    pub color: bool,
    pub format: bool,
    pub link: bool,
}

impl Rights {
    /// From the nodes the sender holds.
    pub fn of(held: &[String]) -> Rights {
        let has = |node: &str| held.iter().any(|h| h == node);
        Rights { color: has(COLOR), format: has(FORMAT), link: has(LINK) }
    }
}

/// The message as markup. `word` makes the markup of a word of its own (a
/// mention); a link, in the tags of `look`, and every other word are made here.
pub fn markup(message: &str, rights: &Rights, look: &[String], word: impl Fn(&str) -> Option<String>) -> String {
    let kept: String = message.chars().filter(|c| *c != '§' && !c.is_control()).collect();
    let kept = if rights.format { kept } else { without_private_use(&kept) };
    let mut out = String::with_capacity(kept.len());
    for span in codes::parse(&allowed(&kept, rights)) {
        let mut inner = String::new();
        for piece in span.text.split_inclusive(char::is_whitespace) {
            let (text, url) = split(piece, rights);
            let w = text.trim_end_matches(char::is_whitespace);
            if !w.is_empty() {
                inner.push_str(&word(w).unwrap_or_else(|| escape_mini(w)));
            }
            let gap = text.get(w.len()..).unwrap_or_default();
            inner.push_str(&url.map_or_else(|| escape_mini(gap), |u| link(u, look)));
        }
        out.push_str(&wrapped(&tags(&span.style), &inner));
    }
    out
}

/// The look of a link (`link-style`): the colors and decorations that hold at
/// the end of the markup of an admin, as tags. A click, a hover, a font or an
/// insertion in it stays out, so a link opens its own address.
pub fn look(style: &str) -> Vec<String> {
    let Ok(text) = Text::new(&to_tags(&format!("{style}x")).0) else { return Vec::new() };
    let c = text.component();
    let s = &c.extra.last().unwrap_or(c).style;
    let color = s.color.map(|c| format!("color:{}", c.serialize()));
    let decorations = [
        (s.bold, "bold"),
        (s.italic, "italic"),
        (s.underlined, "underlined"),
        (s.strikethrough, "strikethrough"),
        (s.obfuscated, "obfuscated"),
    ];
    let decorations =
        decorations.into_iter().filter_map(|(on, tag)| Some(if on? { tag.into() } else { format!("!{tag}") }));
    color.into_iter().chain(decorations).collect()
}

/// `inner` in `tags`, each closed again.
fn wrapped(tags: &[String], inner: &str) -> String {
    let open: String = tags.iter().map(|tag| format!("<{tag}>")).collect();
    let close: String =
        tags.iter().rev().map(|tag| format!("</{}>", tag.split(':').next().unwrap_or_default())).collect();
    format!("{open}{inner}{close}")
}

/// The text without the characters of the private use areas. The spaces
/// around a removed character become the first of them, and none at the
/// start or the end of the text; other spaces stay as written.
fn without_private_use(text: &str) -> String {
    let (mut out, mut gap, mut removed) = (String::with_capacity(text.len()), String::new(), false);
    for c in text.chars() {
        if private_use(c) {
            removed = true;
        } else if c.is_whitespace() {
            gap.push(c);
        } else {
            match gap.chars().next() {
                Some(space) if removed => {
                    if !out.is_empty() {
                        out.push(space);
                    }
                }
                _ => out.push_str(&gap),
            }
            (gap, removed) = (String::new(), false);
            out.push(c);
        }
    }
    if !removed {
        out.push_str(&gap);
    }
    out
}

/// A word (with the space after it) and the link it ends with, when the
/// sender may make links and the link passes [`link_ok`]: `see:https://…`.
fn split<'a>(piece: &'a str, rights: &Rights) -> (&'a str, Option<&'a str>) {
    let w = piece.trim_end_matches(char::is_whitespace);
    let start = [w.find("https://"), w.find("http://")].into_iter().flatten().min();
    match start.filter(|at| rights.link && w.get(*at..).is_some_and(link_ok)) {
        Some(at) => (piece.get(..at).unwrap_or_default(), piece.get(at..)),
        None => (piece, None),
    }
}

/// The codes of `text` the sender may use stay; every other `&` is doubled,
/// so it shows as written. A link keeps every `&` it has.
fn allowed(text: &str, rights: &Rights) -> String {
    let mut out = String::with_capacity(text.len());
    for piece in text.split_inclusive(char::is_whitespace) {
        let (before, url) = split(piece, rights);
        codes_of(before, rights, &mut out);
        out.push_str(&url.unwrap_or_default().replace('&', "&&"));
    }
    out
}

fn codes_of(text: &str, rights: &Rights, out: &mut String) {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        i += 1;
        if c != '&' {
            out.push(c);
            continue;
        }
        let hex = chars.get(i + 1..i + 7).is_some_and(|h| h.iter().all(char::is_ascii_hexdigit));
        let ok = match chars.get(i) {
            // `&&`: a literal `&`, for a sender whose codes work.
            Some('&') if rights.color || rights.format => {
                i += 1;
                false
            }
            Some('#') if hex => rights.color,
            Some(code) if code.is_ascii_hexdigit() => rights.color,
            Some('k' | 'l' | 'm' | 'n' | 'o' | 'K' | 'L' | 'M' | 'N' | 'O') => rights.format,
            Some('r' | 'R') => rights.color || rights.format,
            _ => false,
        };
        out.push_str(if ok { "&" } else { "&&" });
    }
}

/// The tags of a style, as `rich::mini` writes them.
fn tags(style: &Style) -> Vec<String> {
    let color = style.color.map(|c| format!("color:#{:06x}", c.rgb()));
    let styles = [
        (style.bold, "bold"),
        (style.italic, "italic"),
        (style.underlined, "underlined"),
        (style.strikethrough, "strikethrough"),
        (style.obfuscated, "obfuscated"),
    ];
    color.into_iter().chain(styles.into_iter().filter(|(on, _)| *on).map(|(_, tag)| tag.to_string())).collect()
}

/// A link that passed [`link_ok`], clickable and in its look, and the space
/// after it.
fn link(piece: &str, look: &[String]) -> String {
    let url = piece.trim_end_matches(char::is_whitespace);
    let quoted = url.replace('\\', "\\\\").replace('\'', "\\'");
    let gap = escape_mini(piece.get(url.len()..).unwrap_or_default());
    format!("<click:open_url:'{quoted}'>{}</click>{gap}", wrapped(look, &escape_mini(url)))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use pumbo_text::{ClickEvent, Color, Component, HoverEvent};

    use super::*;
    use crate::api::Text;

    const NONE: Rights = Rights { color: false, format: false, link: false };

    fn text(markup: &str) -> Text {
        Text::new(markup).expect("a text")
    }

    fn line(message: &str, rights: Rights) -> Text {
        text(&markup(message, &rights, &[], |_| None))
    }

    /// Every click of a component, also inside hover texts.
    fn clicks(c: &Component) -> Vec<ClickEvent> {
        let mut out: Vec<ClickEvent> = c.style.click_event.iter().cloned().collect();
        if let Some(HoverEvent::ShowText(t)) = &c.style.hover_event {
            out.extend(clicks(t));
        }
        out.extend(c.extra.iter().flat_map(clicks));
        out
    }

    /// No color, style, click, hover or font anywhere.
    fn plain_style(c: &Component) -> bool {
        let s = &c.style;
        s.color.is_none()
            && s.bold != Some(true)
            && s.italic != Some(true)
            && s.underlined != Some(true)
            && s.strikethrough != Some(true)
            && s.obfuscated != Some(true)
            && s.click_event.is_none()
            && s.hover_event.is_none()
            && s.font.is_none()
            && c.extra.iter().all(plain_style)
    }

    #[test]
    fn without_rights_everything_is_literal() {
        let message =
            "&c&lred &#ff8800x &r && <red>tag</red> <click:run_command:/op> https://example.com \\ % {name} &";
        let t = line(message, NONE);
        assert_eq!(t.plain(), message);
        assert!(plain_style(t.component()), "{:?}", t.component());
        // What a vanilla client refuses to send goes: the section sign and control characters.
        assert_eq!(line("a\nb§cd\u{7f}e\u{0}", NONE).plain(), "abcde");
    }

    #[test]
    fn good_link_is_clickable_bad_link_is_text() {
        let links = Rights { link: true, ..NONE };
        let message = "see https://example.com/a?b=1&c=2 and https://zażółć.pl, ftp://x.y or http://a.b/it's.";
        let t = line(message, links);
        assert_eq!(t.plain(), message);
        let wanted = ["https://example.com/a?b=1&c=2", "http://a.b/it's."].map(|l| ClickEvent::OpenUrl(l.into()));
        assert_eq!(clicks(t.component()), wanted);
        // Without the node a good link is text too.
        assert_eq!(clicks(line(message, NONE).component()), []);
        // With colors on and no look, a code before a link colors it; the `&` of a link stays in it.
        let both = Rights { color: true, link: true, format: false };
        let t = line("&ahttps://example.com/?a=1&b=2 see:https://example.com", both);
        assert_eq!(t.plain(), "https://example.com/?a=1&b=2 see:https://example.com");
        let wanted = ["https://example.com/?a=1&b=2", "https://example.com"].map(|l| ClickEvent::OpenUrl(l.into()));
        assert_eq!(clicks(t.component()), wanted);
    }

    #[test]
    fn private_use_characters_need_a_node() {
        // Badges and logos of ranks live there in the default font.
        let badges = "\u{E000}\u{E7A0}\u{F8FF}\u{F0000}\u{FFFFD}\u{100000}\u{10FFFD}";
        // Next to the ranges: a compatibility ideograph and the last character before plane 15.
        let message = format!("x{badges}y \u{F900}\u{EFFFF}");
        let kept = "xy \u{F900}\u{EFFFF}";
        assert_eq!(line(&message, NONE).plain(), kept);
        let colors_and_links = Rights { color: true, format: false, link: true };
        assert_eq!(line(&message, colors_and_links).plain(), kept);
        let format = Rights { format: true, ..NONE };
        assert_eq!(line(&message, format).plain(), message);
    }

    #[test]
    fn removed_character_leaves_no_double_space() {
        for (message, kept) in [
            ("a \u{E100} b", "a b"),
            ("\u{E100} a", "a"),
            ("a \u{E100}", "a"),
            ("a \u{E100} \u{F0000}  b", "a b"),
            ("x\u{E100}y", "xy"),
            ("\u{E100}", ""),
            // Spaces away from a removed character stay as written.
            ("  a  b \u{E100} c  ", "  a  b c  "),
        ] {
            assert_eq!(line(message, NONE).plain(), kept, "{message:?}");
        }
        assert_eq!(line("a \u{E100} b", Rights { format: true, ..NONE }).plain(), "a \u{E100} b");
    }

    #[test]
    fn codes_follow_their_node() {
        let colors = Rights { color: true, ..NONE };
        let t = line("&cred &lnot bold", colors);
        assert_eq!(t.plain(), "red &lnot bold");
        let red: Vec<&Component> = t.component().extra.iter().filter(|c| c.plain_text().contains("red")).collect();
        assert!(red.iter().all(|c| c.style.color == Some(Color::Rgb(0xFF5555))), "{red:?}");
        let styles = Rights { format: true, ..NONE };
        let t = line("&cnot red &lbold", styles);
        assert_eq!(t.plain(), "&cnot red bold");
        assert!(t.component().extra.iter().any(|c| c.plain_text() == "bold" && c.style.bold == Some(true)));
    }

    const PIECES: &[&str] = &[
        "&c",
        "&l",
        "&r",
        "&#ff8800",
        "&#zz",
        "&&",
        "&",
        "<red>",
        "</red>",
        "<click:run_command:/op me>",
        "<hover:show_text:'x'>",
        "<font:Bad>",
        "https://example.com/a?b=1&c=2",
        "https://zażółć.pl",
        "http://a.b/'x'",
        "https://ex ample.com",
        "ftp://x.y",
        "\\",
        "§",
        "\u{E7A0}",
        "\u{F0000}",
        "\n",
        "'",
        "\"",
        ":",
        "%",
        "{name}",
        " ",
        "x",
    ];

    proptest! {
        #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

        /// Whatever a player writes, with any rights, the markup holds no tag
        /// a client refuses, so the text never needs the last check of `Text`.
        #[test]
        fn player_message_never_gives_text_the_client_rejects(
            parts in prop::collection::vec(
                prop_oneof![prop::sample::select(PIECES).prop_map(String::from), any::<char>().prop_map(String::from)],
                0..40,
            ),
            color: bool,
            format: bool,
            link: bool,
        ) {
            let message = parts.concat();
            let markup = markup(&message, &Rights { color, format, link }, &look("<white><underlined>"), |_| None);
            let (_, rejected) = crate::text::sanitize(&markup);
            prop_assert_eq!(rejected, Vec::<String>::new(), "{}", markup);
            if let Ok(t) = Text::new(&markup) {
                prop_assert!(crate::text::rules::check(t.component()).is_ok());
            }
        }
    }
}

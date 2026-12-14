//! Text from admins, players and plugins, held to what a vanilla client takes.
//!
//! Tags follow the MiniMessage subset of `pumbo-text`. [`sanitize`] reads them
//! the way its parser does and turns every tag that breaks a rule of
//! [`rules`] into plain text, so the player sees the tag as written instead of
//! losing the connection. [`crate::api::Text`] then checks the parsed result
//! once more as a whole.

pub mod codes;
pub mod gradient;
pub mod motion;
pub mod rules;
pub mod trusted;
pub mod uri;

use pumbo_text::template::escape_mini;

/// The markup with every tag that breaks a rule of the client written out as
/// plain text, and those tags as they were written.
pub fn sanitize(markup: &str) -> (String, Vec<String>) {
    let mut rejected = Vec::new();
    let out = sanitize_at(markup, 0, &mut rejected);
    (out, rejected)
}

fn sanitize_at(markup: &str, depth: usize, rejected: &mut Vec<String>) -> String {
    let chars: Vec<char> = markup.chars().collect();
    let mut out = String::with_capacity(markup.len());
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        if c == '\\' {
            out.push(c);
            if let Some(&next @ ('<' | '\\')) = chars.get(i + 1) {
                out.push(next);
                i += 1;
            }
            i += 1;
            continue;
        }
        let Some((end, body)) = (c == '<').then(|| tag_at(&chars, i)).flatten() else {
            out.push(c);
            i += 1;
            continue;
        };
        let tag: String = chars.get(i..=end).unwrap_or_default().iter().collect();
        match checked(&body, depth, rejected) {
            Checked::Keep => out.push_str(&tag),
            Checked::Hover(inner) => out.push_str(&format!("<hover:show_text:'{}'>", quote(&inner, '\''))),
            Checked::Refuse => {
                out.push_str(&escape_mini(&tag));
                rejected.push(tag);
            }
        }
        i = end + 1;
    }
    out
}

enum Checked {
    Keep,
    /// A hover text, its own tags checked, to be quoted again.
    Hover(String),
    Refuse,
}

fn checked(body: &str, depth: usize, rejected: &mut Vec<String>) -> Checked {
    let args = split_args(body);
    if let Some(inner) = hover_text(&args, depth) {
        return Checked::Hover(sanitize_at(&inner, depth + 1, rejected));
    }
    let rest = |n: usize| (args.len() > n).then(|| args.get(n..).unwrap_or_default().join(":"));
    let name = args.first().map(|a| a.to_ascii_lowercase()).unwrap_or_default();
    let refuse = |ok: bool| if ok { Checked::Keep } else { Checked::Refuse };
    match name.as_str() {
        "click" => match (args.get(1), rest(2)) {
            (Some(action), Some(value)) => refuse(rules::click_ok(&action.to_ascii_lowercase(), &value)),
            _ => Checked::Keep,
        },
        "font" => refuse(rest(1).is_none_or(|font| rules::font_ok(&font))),
        _ => Checked::Keep,
    }
}

/// The tag that starts at `start` (a `<`), as the parser of `pumbo-text` reads
/// it: the index of its closing `>` (outside quotes) and the text between the
/// brackets. `None`: the `<` is plain text.
pub(crate) fn tag_at(chars: &[char], start: usize) -> Option<(usize, String)> {
    let mut body = String::new();
    let mut quote: Option<char> = None;
    let mut i = start + 1;
    while let Some(&c) = chars.get(i) {
        match quote {
            Some(q) => {
                if c == '\\'
                    && let Some(&next) = chars.get(i + 1)
                {
                    body.push(c);
                    body.push(next);
                    i += 2;
                    continue;
                }
                if c == q {
                    quote = None;
                }
                body.push(c);
            }
            None => match c {
                '>' => return (!body.is_empty()).then_some((i, body)),
                '<' => return None,
                '\'' | '"' => {
                    quote = Some(c);
                    body.push(c);
                }
                _ => body.push(c),
            },
        }
        i += 1;
    }
    None
}

/// The text of a hover tag, `hover:show_text:…` split into `args`, while
/// `depth` hovers around it leave room for one more; `None` for another tag.
pub(crate) fn hover_text(args: &[String], depth: usize) -> Option<String> {
    let named = |n: usize, name: &str| args.get(n).is_some_and(|a| a.eq_ignore_ascii_case(name));
    let hover = named(0, "hover") && named(1, "show_text") && args.len() > 2 && depth < rules::MAX_HOVER_DEPTH;
    hover.then(|| args.get(2..).unwrap_or_default().join(":"))
}

/// `text` for the argument of a tag quoted with `mark`: its backslashes and
/// marks escaped, so the argument ends where the admin ends it.
pub fn quote(text: &str, mark: char) -> String {
    text.replace('\\', "\\\\").replace(mark, &format!("\\{mark}"))
}

/// The arguments of a tag split on colons outside quotes, quotes removed and
/// `\'`, `\"` and `\\` unescaped inside them, as `pumbo-text` does.
pub(crate) fn split_args(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut it = body.chars().peekable();
    while let Some(c) = it.next() {
        match quote {
            Some(q) => {
                if c == '\\'
                    && let Some(&next) = it.peek()
                    && (next == q || next == '\\')
                {
                    cur.push(next);
                    it.next();
                    continue;
                }
                if c == q {
                    quote = None;
                } else {
                    cur.push(c);
                }
            }
            None => match c {
                ':' => out.push(std::mem::take(&mut cur)),
                '\'' | '"' if cur.is_empty() => quote = Some(c),
                _ => cur.push(c),
            },
        }
    }
    out.push(cur);
    out
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use pumbo_text::{ClickEvent, Component, HoverEvent};

    use crate::api::{Text, TextError};

    use super::rules;

    /// Every click event of a component, also inside hover texts.
    fn clicks(c: &Component) -> Vec<ClickEvent> {
        let mut out: Vec<ClickEvent> = c.style.click_event.iter().cloned().collect();
        if let Some(HoverEvent::ShowText(t)) = &c.style.hover_event {
            out.extend(clicks(t));
        }
        out.extend(c.extra.iter().flat_map(clicks));
        out
    }

    fn text(markup: &str) -> Text {
        Text::new(markup).expect("a text")
    }

    #[test]
    fn link_without_http_stays_text() {
        for markup in ["<click:open_url:ftp://example.com>go</click>", "<click:open_url:example.com>go"] {
            let t = text(markup);
            assert_eq!(clicks(t.component()), vec![]);
            assert!(t.plain().contains("<click:open_url:"), "{}", t.plain());
        }
        let t = text("<click:open_url:https://example.com>go");
        assert_eq!(clicks(t.component()), vec![ClickEvent::OpenUrl("https://example.com".into())]);
    }

    #[test]
    fn link_with_a_bad_character_stays_text() {
        for link in
            ["'https://example.com/a b'", "https://example.com/a|b", "https://zażółć.pl", "https://ex_ample.com"]
        {
            assert_eq!(clicks(text(&format!("<click:open_url:{link}>go")).component()), vec![], "{link}");
        }
    }

    #[test]
    fn bad_percent_escape_stays_text() {
        for link in ["https://example.com/%zz", "https://example.com/%4", "https://example.com/100%"] {
            assert_eq!(clicks(text(&format!("<click:open_url:{link}>go")).component()), vec![], "{link}");
        }
        assert_eq!(clicks(text("<click:open_url:https://example.com/%41>go").component()).len(), 1);
    }

    #[test]
    fn open_file_stays_text() {
        let t = text("<click:open_file:/etc/passwd>x</click>");
        assert_eq!(clicks(t.component()), vec![]);
        assert!(t.plain().starts_with("<click:open_file:/etc/passwd>x"));
    }

    #[test]
    fn command_with_a_section_sign_stays_text() {
        for command in ["'/say §ax'", "'/say \u{7f}'", "'/say \u{1}'"] {
            assert_eq!(clicks(text(&format!("<click:run_command:{command}>x")).component()), vec![], "{command}");
            assert_eq!(clicks(text(&format!("<click:suggest_command:{command}>x")).component()), vec![], "{command}");
        }
        assert_eq!(clicks(text("<click:run_command:'/say hi'>x").component()).len(), 1);
    }

    #[test]
    fn command_over_256_chars_stays_text() {
        let long = format!("/{}", "a".repeat(256));
        assert_eq!(clicks(text(&format!("<click:run_command:{long}>x")).component()), vec![]);
        let fits = format!("/{}", "a".repeat(255));
        assert_eq!(clicks(text(&format!("<click:run_command:{fits}>x")).component()).len(), 1);
    }

    #[test]
    fn font_must_be_an_identifier() {
        for font in ["Minecraft:Uniform", "a b", "minecraft:", ":x", "x:y:z"] {
            let t = text(&format!("<font:'{font}'>x"));
            assert_eq!(t.component().style.font, None, "{font}");
        }
        for font in ["minecraft:uniform", "uniform", "tabasco:img", "a.b-c_d:e/f"] {
            assert_eq!(text(&format!("<font:{font}>x")).component().style.font.as_deref(), Some(font));
        }
    }

    #[test]
    fn page_zero_stays_text() {
        assert_eq!(clicks(text("<click:change_page:0>x").component()), vec![]);
        assert_eq!(clicks(text("<click:change_page:-1>x").component()), vec![]);
        assert_eq!(clicks(text("<click:change_page:1>x").component()), vec![ClickEvent::ChangePage(1)]);
    }

    #[test]
    fn ninth_hover_level_stays_text() {
        let mut markup = String::from("<click:open_file:x>bottom");
        for _ in 0..9 {
            markup = format!("<hover:show_text:'{}'>up", markup.replace('\\', "\\\\").replace('\'', "\\'"));
        }
        let t = text(&markup);
        let mut level = t.component().clone();
        let mut depth = 0;
        while let Some(HoverEvent::ShowText(inner)) = level.style.hover_event.clone() {
            depth += 1;
            level = *inner;
        }
        assert_eq!(depth, 8);
        assert!(level.plain_text().contains("<hover:show_text:"), "{}", level.plain_text());
        assert_eq!(clicks(t.component()), vec![]);
    }

    #[test]
    fn text_over_8_kib_is_refused() {
        assert!(Text::new(&"a".repeat(8 * 1024)).is_ok());
        assert!(matches!(Text::new(&"a".repeat(8 * 1024 + 1)), Err(TextError::TooLong(_))));
    }

    const PIECES: &[&str] = &[
        "<click:open_url:",
        "<click:open_file:",
        "<click:run_command:",
        "<click:change_page:",
        "<click:suggest_command:'",
        "https://example.com/",
        "ftp://x",
        "<hover:show_text:'",
        "<hover:show_text:\"",
        "<font:",
        "minecraft:uniform",
        "Bad Font",
        "</click>",
        "</hover>",
        "<red>",
        "<#00ff00>",
        "</>",
        "<reset>",
        "<",
        ">",
        "'",
        "\"",
        "\\",
        ":",
        "#",
        "%",
        "%zz",
        "§",
        "0",
        "/say hi",
        "\u{7f}",
        " ",
        "x",
    ];

    proptest! {
        #[test]
        fn any_markup_gives_text_or_an_error_never_a_panic(parts in prop::collection::vec(
            prop_oneof![prop::sample::select(PIECES).prop_map(String::from), any::<char>().prop_map(String::from)],
            0..48,
        )) {
            let markup = parts.concat();
            if let Ok(t) = Text::new(&markup) {
                prop_assert!(rules::check(t.component()).is_ok());
            }
        }
    }
}

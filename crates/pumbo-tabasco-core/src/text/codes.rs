//! Legacy codes (`&a`, `&l`, `&#rrggbb`) next to tags.
//!
//! Admins write both in one text. [`to_tags`] turns the codes into tags only
//! outside `<…>` and leaves every tag of the admin as written. A colour closes
//! the codes before it, as in the game; `&r` closes them all. The table of
//! codes is the one of `pumbo-common`.

use pumbo_common::text::Named;

use super::tag_at;

/// The text with codes as tags, and the tags that hold a code (it stays as
/// written there; validation reports it). Each run of text gets the tags of
/// its codes around it, opened and closed next to it, so a tag of the admin
/// never lands between them and every closing tag finds its own.
pub fn to_tags(input: &str) -> (String, Vec<String>) {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut run = Run::default();
    let mut reported = Vec::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let next = chars.get(i + 1).copied();
        if c == '\\' {
            run.text.push(c);
            if let Some(n @ ('<' | '\\')) = next {
                run.text.push(n);
                i += 1;
            }
            i += 1;
            continue;
        }
        if c == '<'
            && let Some((end, body)) = tag_at(&chars, i)
        {
            run.flush(&mut out);
            let tag: String = chars.get(i..=end).unwrap_or_default().iter().collect();
            if has_code(&body) {
                reported.push(tag.clone());
            }
            out.push_str(&tag);
            i = end + 1;
            continue;
        }
        if c != '&' {
            run.text.push(c);
            i += 1;
            continue;
        }
        let hex: Option<String> =
            chars.get(i + 2..i + 8).filter(|h| h.iter().all(char::is_ascii_hexdigit)).map(|h| h.iter().collect());
        match (next, hex) {
            (Some('&'), _) => {
                run.text.push('&');
                i += 2;
            }
            (Some('#'), Some(hex)) => {
                run.color(&mut out, format!("#{}", hex.to_ascii_lowercase()));
                i += 8;
            }
            (Some(code), _) if Named::from_code(code).is_some() => {
                run.color(&mut out, Named::from_code(code).map_or("white", Named::name).to_string());
                i += 2;
            }
            (Some(code), _) if code.eq_ignore_ascii_case(&'r') => {
                run.flush(&mut out);
                run.tags.clear();
                i += 2;
            }
            (Some(code), _) if format_tag(code).is_some() => {
                let tag = format_tag(code).unwrap_or_default();
                if !run.tags.iter().any(|t| t == tag) {
                    run.flush(&mut out);
                    run.tags.push(tag.to_string());
                }
                i += 2;
            }
            _ => {
                run.text.push('&');
                i += 1;
            }
        }
    }
    run.flush(&mut out);
    (out, reported)
}

/// Text waiting for its tags, and the tags of the codes so far (a colour
/// first).
#[derive(Default)]
struct Run {
    tags: Vec<String>,
    text: String,
}

impl Run {
    fn flush(&mut self, out: &mut String) {
        if self.text.is_empty() {
            return;
        }
        for tag in &self.tags {
            out.push_str(&format!("<{tag}>"));
        }
        out.push_str(&std::mem::take(&mut self.text));
        for tag in self.tags.iter().rev() {
            out.push_str(&format!("</{tag}>"));
        }
    }

    /// A colour ends the codes before it, as in the game.
    fn color(&mut self, out: &mut String, color: String) {
        self.flush(out);
        self.tags.clear();
        self.tags.push(color);
    }
}

fn format_tag(code: char) -> Option<&'static str> {
    match code.to_ascii_lowercase() {
        'k' => Some("obfuscated"),
        'l' => Some("bold"),
        'm' => Some("strikethrough"),
        'n' => Some("underlined"),
        'o' => Some("italic"),
        _ => None,
    }
}

/// Whether a tag holds something that would be a code outside it.
fn has_code(body: &str) -> bool {
    let chars: Vec<char> = body.chars().collect();
    chars.iter().enumerate().any(|(i, &c)| {
        c == '&'
            && chars.get(i + 1).is_some_and(|&n| {
                Named::from_code(n).is_some()
                    || format_tag(n).is_some()
                    || n.eq_ignore_ascii_case(&'r')
                    || (n == '#' && chars.get(i + 2..i + 8).is_some_and(|h| h.iter().all(char::is_ascii_hexdigit)))
            })
            && chars.get(i.wrapping_sub(1)) != Some(&'&')
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use pumbo_text::{ClickEvent, Color, Component, NamedColor};

    use super::*;
    use crate::api::Text;

    /// The text runs of a parsed text with their style.
    fn runs(markup: &str) -> Vec<(String, Component)> {
        let text = Text::new(markup).expect("a text");
        let root = text.component().clone();
        let mut out = Vec::new();
        let mut stack = vec![root];
        while let Some(c) = stack.pop() {
            if let pumbo_text::Content::Text(t) = &c.content
                && !t.is_empty()
            {
                out.push((t.clone(), c.clone()));
            }
            stack.extend(c.extra.iter().rev().cloned());
        }
        out
    }

    fn style_of<'a>(runs: &'a [(String, Component)], text: &str) -> &'a pumbo_text::Style {
        &runs.iter().find(|(t, _)| t == text).expect("the run").1.style
    }

    #[test]
    fn color_closes_earlier_codes() {
        let (markup, _) = to_tags("&l&nBold&cRed&oRedItalic&rPlain&#FF8800Hex");
        let r = runs(&markup);
        assert_eq!(style_of(&r, "Bold").bold, Some(true));
        assert_eq!(style_of(&r, "Bold").underlined, Some(true));
        let red = style_of(&r, "Red");
        assert_eq!((red.color, red.bold, red.underlined), (Some(Color::Named(NamedColor::Red)), None, None));
        assert_eq!(style_of(&r, "RedItalic").italic, Some(true));
        assert_eq!(style_of(&r, "RedItalic").color, Some(Color::Named(NamedColor::Red)));
        assert_eq!(style_of(&r, "Plain").color, None);
        assert_eq!(style_of(&r, "Plain").italic, None);
        assert_eq!(style_of(&r, "Hex").color, Some(Color::Rgb(0xFF8800)));
        assert_eq!(to_tags("a && b &z").0, "a & b &z");
    }

    #[test]
    fn tags_of_the_admin_stay_untouched() {
        let input = "<click:run_command:'/say &a hi'>&aClick</click> <hover:show_text:'&cno'>\\<b> &6x";
        let (markup, _) = to_tags(input);
        assert!(markup.starts_with("<click:run_command:'/say &a hi'><green>Click</green></click>"), "{markup}");
        assert!(markup.contains("<hover:show_text:'&cno'><green>\\<b> </green><gold>x</gold>"), "{markup}");
        let text = Text::new(&markup).expect("a text");
        let r = runs(&markup);
        assert_eq!(style_of(&r, "Click").click_event, Some(ClickEvent::RunCommand("/say &a hi".into())));
        assert!(text.plain().contains("<b>"));
        assert_eq!(style_of(&r, "x").color, Some(Color::Named(NamedColor::Gold)));
    }

    #[test]
    fn code_inside_a_tag_is_reported() {
        let (_, reported) = to_tags("<hover:show_text:'&cRed'>x</hover> <red>&lok <font:'a&#ff0000'>y");
        assert_eq!(reported, vec!["<hover:show_text:'&cRed'>".to_string(), "<font:'a&#ff0000'>".to_string()]);
        assert_eq!(to_tags("<click:run_command:'/a && b'>x").1, Vec::<String>::new());
    }

    const PIECES: &[&str] = &[
        "&",
        "&a",
        "&l",
        "&r",
        "&#",
        "&#ff00Aa",
        "&&",
        "<",
        ">",
        "'",
        "\\",
        "<red>",
        "</red>",
        "<hover:show_text:'",
        "x",
    ];

    proptest! {
        #[test]
        fn codes_never_panic(parts in prop::collection::vec(
            prop_oneof![prop::sample::select(PIECES).prop_map(String::from), any::<char>().prop_map(String::from)],
            0..40,
        )) {
            let (markup, _) = to_tags(&parts.concat());
            let _ = Text::new(&markup);
        }
    }
}

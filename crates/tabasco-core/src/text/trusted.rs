//! Values an admin wrote: the rank texts of PumboPerms. Their `&` codes,
//! colors, decorations, gradients, `<reset>` and images work; every other tag
//! shows as written, so a rank text brings no click, hover, insertion or font;
//! and whatever such a value opens ends with it.

use pumbo_text::Color;
use pumbo_text::template::{Placeholder, escape_mini};

use super::gradient::Gradient;
use super::{codes, split_args, tag_at};
use crate::perms::PLUGIN;

/// The decorations a value may open, by their full names.
const DECORATIONS: [&str; 5] = ["bold", "italic", "underlined", "strikethrough", "obfuscated"];

/// A placeholder whose value an admin wrote: every `%pumboperms_*%`, and with
/// it `{prefix}` and `{suffix}`.
pub fn trusted(placeholder: &Placeholder) -> bool {
    placeholder.split().is_some_and(|(namespace, _)| namespace == PLUGIN)
}

/// A value an admin wrote, as markup: its codes, colors, decorations and
/// gradients work, `<img:name>` is what `image` gives for `name` or nothing,
/// every other tag shows as written, and what it opens ends with it.
pub fn markup(value: &str, image: &mut dyn FnMut(&str) -> Option<String>) -> String {
    read(value, image).0
}

/// The colors and decorations in force at the end of such a value, and its
/// gradient, as tags; the text of the value does not show.
pub fn style_tags(value: &str) -> Vec<String> {
    let (_, open) = read(&format!("{value}x"), &mut |_| None);
    let color = open.iter().rev().find_map(|tag| Color::parse(tag)).map(|c| format!("color:#{:06x}", c.rgb()));
    let decorations = DECORATIONS.into_iter().filter(|d| open.iter().any(|tag| tag == d)).map(String::from);
    let gradient = open.iter().rev().find(|tag| Gradient::parse(tag).is_some()).cloned();
    color.into_iter().chain(decorations).chain(gradient).collect()
}

/// The markup of a value, and the tags it holds open at its last character
/// that shows, as written: a color or a decoration by its name in lower
/// case, a gradient whole.
fn read(value: &str, image: &mut dyn FnMut(&str) -> Option<String>) -> (String, Vec<String>) {
    let tagged = codes::outside_tags(&backslashes(&value.replace(['§', '\u{0}'], "")));
    let chars: Vec<char> = tagged.chars().collect();
    let mut out = String::with_capacity(tagged.len());
    // What the value opened and has not closed, the last one last.
    let mut open: Vec<String> = Vec::new();
    let (mut at_end, mut moved) = (Vec::new(), false);
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let Some((end, body)) = (c == '<').then(|| tag_at(&chars, i)).flatten() else {
            // Every backslash left escapes the character after it.
            let length = if c == '\\' && chars.get(i + 1).is_some() { 2 } else { 1 };
            out.extend(chars.get(i..i + length).unwrap_or_default());
            if moved {
                at_end.clone_from(&open);
                moved = false;
            }
            i += length;
            continue;
        };
        let tag: String = chars.get(i..=end).unwrap_or_default().iter().collect();
        i = end + 1;
        moved = true;
        let lower = body.to_ascii_lowercase();
        if let Some(name) = lower.strip_prefix('/') {
            // A closing tag of the value, or text: it may not end a tag of the admin.
            match open.iter().rposition(|tag| closes(name, tag)) {
                Some(at) => {
                    out.push_str(&tag);
                    shut(&mut open, at);
                }
                None => out.push_str(&escape_mini(&tag)),
            }
        } else if lower == "reset" {
            close_all(&mut open, &mut out);
        } else if let [img, name] = split_args(&body).as_slice()
            && img.eq_ignore_ascii_case("img")
            && !name.is_empty()
        {
            out.push_str(&image(name).unwrap_or_default());
        } else if Gradient::parse(&body).is_some() || Color::parse(&lower).is_some() || DECORATIONS.contains(&&*lower) {
            out.push_str(&tag);
            open.push(if Gradient::parse(&body).is_some() { body } else { lower });
        } else {
            out.push_str(&escape_mini(&tag));
        }
    }
    close_all(&mut open, &mut out);
    (out, at_end)
}

/// Whether `</name>` closes `tag`, which the value opened: `</gradient>` a
/// gradient, any other the color or decoration of the same name.
fn closes(name: &str, tag: &str) -> bool {
    let gradient = Gradient::parse(tag).is_some();
    if name == "gradient" { gradient } else { name == tag && !gradient }
}

/// Takes the tag at `at` off: a gradient alone, any other tag with the tags
/// that are no gradient after it, as the parser of `pumbo-text` ends them.
fn shut(open: &mut Vec<String>, at: usize) {
    let gradient = open.get(at).is_some_and(|tag| Gradient::parse(tag).is_some());
    let mut index = 0;
    open.retain(|tag| {
        let keep = index < at || (index > at && (gradient || Gradient::parse(tag).is_some()));
        index += 1;
        keep
    });
}

/// Closes every tag the value opened, the last one first.
fn close_all(open: &mut Vec<String>, out: &mut String) {
    while let Some(tag) = open.pop() {
        let name = if Gradient::parse(&tag).is_some() { "gradient" } else { tag.as_str() };
        out.push_str(&format!("</{name}>"));
    }
}

/// A backslash that escapes no `<` and no backslash, doubled: it shows, and
/// cannot escape a tag of the admin after the value.
fn backslashes(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '\\' {
            match chars.next_if(|next| matches!(next, '<' | '\\')) {
                Some(next) => out.push(next),
                None => out.push('\\'),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use pumbo_text::Component;

    use super::*;
    use crate::api::Text;
    use crate::text::gradient::tests::colors;

    fn text(markup: &str) -> Text {
        Text::new(markup).expect("a text")
    }

    /// The markup of a rank text where no image shows.
    fn rank(value: &str) -> String {
        markup(value, &mut |_| None)
    }

    /// No click, hover, insertion or font anywhere in the component.
    fn no_events(c: &Component) -> bool {
        let style = &c.style;
        style.click_event.is_none()
            && style.hover_event.is_none()
            && style.insertion.is_none()
            && style.font.is_none()
            && c.extra.iter().all(no_events)
    }

    const RED: Option<u32> = Some(0xFF5555);

    #[test]
    fn rank_text_brings_colors_and_decorations() {
        let shown = colors(&text(&rank("<red>Admin</red> <#ff8800><bold>x</bold>")));
        let mut wanted: Vec<(char, Option<u32>, bool)> = "Admin".chars().map(|c| (c, RED, false)).collect();
        wanted.extend([(' ', None, false), ('x', Some(0xFF8800), true)]);
        assert_eq!(shown, wanted);
        // Codes work as in any text of the admin.
        assert_eq!(colors(&text(&rank("&c&lA"))), [('A', RED, true)]);
    }

    #[test]
    fn rank_text_brings_no_click_hover_or_font() {
        let value = "<click:run_command:/op me><hover:show_text:'&cx'><font:uniform><insert:y>Steve";
        let shown = text(&rank(value));
        assert_eq!(shown.plain(), value);
        assert!(no_events(shown.component()), "{shown:?}");
        // Only the full names of tags: the short ones show as written.
        let short = "<b>b</b><i>i</i><color:#ff0000>c</color><!bold>d<br>";
        let shown = text(&rank(short));
        assert_eq!(shown.plain(), short);
        assert!(colors(&shown).iter().all(|(_, rgb, bold)| rgb.is_none() && !bold), "{shown:?}");
    }

    #[test]
    fn what_a_rank_text_opens_ends_with_it() {
        for value in ["<red>[A]", "<gradient:#ff0000:#0000ff>[A]", "&c&l[A]", "<bold><#ff8800>[A]"] {
            let shown = colors(&text(&format!("{} after", rank(value))));
            let after: String = shown.iter().skip(3).map(|(c, _, _)| c).collect();
            assert_eq!(after, " after", "{value}");
            assert!(shown.iter().skip(3).all(|(_, rgb, bold)| rgb.is_none() && !bold), "{value}: {shown:?}");
        }
        // `<reset>` ends what the value opened, and not the color around it.
        let shown = colors(&text(&format!("<gold>{}c", rank("<red><bold>a<reset>b"))));
        let gold = Some(0xFFAA00);
        assert_eq!(shown, [('a', RED, true), ('b', gold, false), ('c', gold, false)]);
    }

    #[test]
    fn rank_text_leaves_the_tags_around_it_alone() {
        // A backslash at the end escapes nothing after the value.
        let shown = text(&format!("{}<red>x", rank("[A]\\")));
        assert_eq!(shown.plain(), "[A]\\x");
        assert_eq!(colors(&shown).last(), Some(&('x', RED, false)));
        // A closing tag the value did not open shows as written and closes nothing.
        let shown = text(&format!("<red>{}y", rank("</red>x")));
        assert_eq!(shown.plain(), "</red>xy");
        assert!(colors(&shown).iter().all(|(_, rgb, _)| *rgb == RED), "{shown:?}");
        // `\<` still writes a `<`.
        assert_eq!(text(&rank("\\<3 \\\\")).plain(), "<3 \\");
    }

    #[test]
    fn long_rank_text_with_a_code_for_each_character_shows() {
        let value: String = (0..200).map(|i| format!("&#{:06x}{}", i * 0x010101, i % 10)).collect();
        let shown = Text::new(&rank(&value)).expect("still a text");
        assert_eq!(shown.plain().chars().count(), 200);
        assert_eq!(colors(&shown).get(1), Some(&('1', Some(0x010101), false)));
    }

    #[test]
    fn only_values_of_pumboperms_are_trusted() {
        let placeholder = |name: &str| Placeholder { name: name.into(), arg: None, context: None };
        for name in ["pumboperms_prefix", "pumboperms_meta"] {
            assert!(trusted(&placeholder(name)), "{name}");
        }
        for name in ["player_name", "pumboperms", "tabasco_world", "xpumboperms_prefix", "PumboPerms_prefix"] {
            assert!(!trusted(&placeholder(name)), "{name}");
        }
    }
}

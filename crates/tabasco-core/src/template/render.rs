//! One render of a [`Template`]: markup for [`crate::api::Text::new`].

use std::borrow::Cow;

use pumbo_common::rich;
use pumbo_common::text as codes;
use pumbo_text::template::escape_mini;

use super::{Ask, Part, Placeholder, Template};
use crate::text::trusted;

/// What a render gets for a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fill {
    Value(String),
    /// Nobody answers it.
    Unresolved,
    /// No answer yet.
    Pending,
}

impl Template {
    /// The markup with every placeholder, slot and reference filled; an
    /// unanswered value is unresolved. See [`Template::fill`].
    pub fn render(&self, slots: &[(&str, &str)], keep: bool, mut ask: impl FnMut(Ask) -> Option<String>) -> String {
        let fill = |a: Ask| ask(a).map_or(Fill::Unresolved, Fill::Value);
        self.fill(slots, keep, fill).unwrap_or_default()
    }

    /// The markup with every placeholder, slot and reference filled, or
    /// `None` while a value is pending. A value goes in through `rich::mini`:
    /// its codes become tags that close themselves and every `<` stays text,
    /// so a value never brings a click, a hover or a font. A rank text of
    /// PumboPerms brings its colors, decorations and gradients too
    /// (`text::trusted`). A slot goes in
    /// literally. Inside the quoted argument of a tag, what goes in keeps its
    /// quotes and backslashes there, so the tag stays whole. The fallback of a placeholder stands in for an empty value
    /// and for one nobody answers; without a fallback, an unresolved
    /// placeholder is written back as it was written when `keep` is set, and
    /// left out otherwise. Nothing is scanned a second time.
    pub fn fill(&self, slots: &[(&str, &str)], keep: bool, mut ask: impl FnMut(Ask) -> Fill) -> Option<String> {
        fill_parts(&self.parts, slots, keep, &mut ask)
    }
}

fn fill_parts(
    parts: &[Part],
    slots: &[(&str, &str)],
    keep: bool,
    ask: &mut dyn FnMut(Ask<'_>) -> Fill,
) -> Option<String> {
    let mut out = String::new();
    // The tags of every open `<style:…>`, the last one last.
    let mut styles: Vec<Vec<String>> = Vec::new();
    let mut quote = None;
    for part in parts {
        match part {
            Part::Quote(now) => quote = *now,
            Part::Markup(markup) => out.push_str(markup),
            Part::Style(p, fallback) => {
                let codes = match (ask(Ask::Value(p)), fallback) {
                    (Fill::Pending, _) => return None,
                    (Fill::Value(value), _) if !value.is_empty() => value,
                    (Fill::Value(_) | Fill::Unresolved, Some(fallback)) => fallback.clone(),
                    (Fill::Unresolved, None) if keep => {
                        out.push_str(&escape_mini(&p.written()));
                        String::new()
                    }
                    (Fill::Value(_) | Fill::Unresolved, None) => String::new(),
                };
                let tags = if trusted::trusted(p) { trusted::style_tags(&codes) } else { style_tags(&codes) };
                tags.iter().for_each(|tag| out.push_str(&format!("<{tag}>")));
                styles.push(tags);
            }
            Part::StyleEnd => {
                for tag in styles.pop().unwrap_or_default().iter().rev() {
                    out.push_str(&format!("</{}>", tag.split(':').next().unwrap_or_default()));
                }
            }
            Part::Value(p, fallback) => match (ask(Ask::Value(p)), fallback) {
                (Fill::Pending, _) => return None,
                (Fill::Value(value), Some(fallback)) if value.is_empty() => {
                    out.push_str(&fill_parts(fallback, slots, keep, ask)?);
                }
                (Fill::Unresolved, Some(fallback)) => out.push_str(&fill_parts(fallback, slots, keep, ask)?),
                (Fill::Value(value), _) => out.push_str(&quoted(&value_markup(p, &value, ask), quote)),
                (Fill::Unresolved, None) if keep => out.push_str(&escape_mini(&p.written())),
                (Fill::Unresolved, None) => {}
            },
            // Empty without an answer, also with `keep`.
            Part::Soft(p) => match ask(Ask::Value(p)) {
                Fill::Value(value) => out.push_str(&quoted(&value_markup(p, &value, ask), quote)),
                Fill::Unresolved => {}
                Fill::Pending => return None,
            },
            Part::Slot(name) => match slots.iter().find(|(n, _)| n == name) {
                Some((_, value)) => out.push_str(&quoted(&escape_mini(value), quote)),
                None => out.push_str(&format!("{{{name}}}")),
            },
            // Markup of the admin, from another file; it waits for its values too.
            Part::Animation(name) => match ask(Ask::Animation(name)) {
                Fill::Value(markup) => out.push_str(&quoted(&markup, quote)),
                Fill::Unresolved => {}
                Fill::Pending => return None,
            },
            Part::Condition(name) => match ask(Ask::Condition(name)) {
                Fill::Value(markup) => out.push_str(&quoted(&markup, quote)),
                Fill::Unresolved => {}
                Fill::Pending => return None,
            },
            // Markup of the compiler: a glyph of the resource pack.
            Part::Image { glyph, .. } => out.push_str(glyph),
        }
    }
    Some(out)
}

/// A piece a render fills in, in the argument of a tag quoted with `quote`:
/// its backslashes and quotes escaped, so the argument ends where the admin
/// ends it.
fn quoted(piece: &str, quote: Option<char>) -> Cow<'_, str> {
    match quote {
        Some(quote) => Cow::Owned(piece.replace('\\', "\\\\").replace(quote, &format!("\\{quote}"))),
        None => Cow::Borrowed(piece),
    }
}

/// The value of `placeholder` as markup: without `§`, which a vanilla client
/// reads as a code inside the text of a component, without the character
/// that marks the place of a chat message in a format
/// (`modules/chat/format.rs`), and through `rich::mini`, or as a rank text
/// whose images `ask` gives.
fn value_markup(placeholder: &Placeholder, value: &str, ask: &mut dyn FnMut(Ask<'_>) -> Fill) -> String {
    if trusted::trusted(placeholder) {
        let mut image = |name: &str| match ask(Ask::Image(name)) {
            Fill::Value(markup) => Some(markup),
            Fill::Unresolved | Fill::Pending => None,
        };
        return trusted::markup(value, &mut image);
    }
    rich::mini(&value.replace(['§', '\u{0}'], ""))
}

/// The colors and decorations in force at the end of a value, as tags. Only
/// its `&` codes count, so a value never brings a click, a hover, a font or
/// an insertion, and its text does not show.
fn style_tags(value: &str) -> Vec<String> {
    let spans = codes::parse(&format!("{}x", value.replace(['§', '\u{0}'], "")));
    let Some(style) = spans.last().map(|span| &span.style) else { return Vec::new() };
    let color = style.color.map(|c| format!("color:#{:06x}", c.rgb()));
    let decorations = [
        (style.bold, "bold"),
        (style.italic, "italic"),
        (style.underlined, "underlined"),
        (style.strikethrough, "strikethrough"),
        (style.obfuscated, "obfuscated"),
    ];
    color.into_iter().chain(decorations.into_iter().filter(|(on, _)| *on).map(|(_, tag)| tag.into())).collect()
}

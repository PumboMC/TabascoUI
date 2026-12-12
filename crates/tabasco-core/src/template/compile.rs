//! From the text of an admin to a [`Template`].

use std::collections::BTreeMap;

use pumbo_text::template::{Segment, Template as Parsed};

use super::{Part, Template, fallback, soft};
use crate::pack::glyph_markup;
use crate::text::{codes, motion, split_args, tag_at};

/// A compiled template and what validation reports about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    pub template: Template,
    pub warnings: Vec<String>,
}

/// Compiles the text of an admin: fallbacks leave it first, then codes become
/// tags, and placeholders, slots and references are taken apart. An error
/// refuses the text; a warning keeps it. An image shows nothing; see
/// [`compile_with`].
pub fn compile(source: &str) -> Result<Compiled, String> {
    compile_with(source, &BTreeMap::new())
}

/// [`compile`] with the characters of the images that show
/// (`pack::glyphs`, none while the pack has no address): `<img:name>` is the
/// character of `name` in the font of the pack, white, so that the image
/// keeps its own colors.
pub fn compile_with(source: &str, glyphs: &BTreeMap<String, char>) -> Result<Compiled, String> {
    let mut split = fallback::split(source);
    let (markup, in_tags) = codes::to_tags(&split.text);
    let mut warnings: Vec<String> =
        in_tags.into_iter().map(|tag| format!("the color code inside {tag} stays as written")).collect();
    let parsed = Parsed::parse(&markup).map_err(|e| e.to_string())?;
    if !split.fallbacks.is_empty() && parsed.placeholders().count() != split.count {
        return Err("a color code inside a placeholder mixes up the fallbacks of this text".into());
    }
    let mut parts = Vec::new();
    // The number of the next placeholder, in the order of the parser.
    let mut number = 0;
    let mut segments = parsed.segments.into_iter().peekable();
    while let Some(segment) = segments.next() {
        match segment {
            Segment::Literal(text) => literal(&text, glyphs, &mut parts),
            Segment::Arg(name) => match soft::placeholder(&name) {
                Some(rank) => parts.push(Part::Soft(rank)),
                None => parts.push(Part::Slot(name)),
            },
            Segment::Placeholder(p) if p.context.is_some() => {
                return Err(format!("{}: a context (@...) has no meaning on Pumpkin", p.written()));
            }
            Segment::Placeholder(p) => {
                let fallback = split.fallbacks.remove(&number);
                number += 1;
                match (p.name.as_str(), &p.arg) {
                    ("animation" | "condition", Some(_)) if fallback.is_some() => {
                        return Err(format!("{}: only a placeholder has a fallback", p.written()));
                    }
                    ("animation", Some(name)) => parts.push(Part::Animation(name.clone())),
                    ("condition", Some(name)) => parts.push(Part::Condition(name.clone())),
                    _ => {
                        if p.arg.as_deref().is_some_and(|arg| !arg.chars().all(pie_char)) {
                            warnings.push(format!(
                                "{}: PumpkinPIE takes only letters, digits and _ . - : / in an argument",
                                p.written()
                            ));
                        }
                        // Only the codes of the value count, and those of the fallback.
                        if style_tag(&mut parts, segments.peek_mut()) {
                            parts.push(Part::Style(p, fallback));
                            continue;
                        }
                        // Text of the admin without a `%`, so without a fallback of its own.
                        let fallback = fallback.map(|f| compile_with(&f, glyphs)).transpose()?;
                        let fallback = fallback.map(|f| {
                            warnings.extend(f.warnings);
                            f.template.parts
                        });
                        parts.push(Part::Value(p, fallback));
                    }
                }
            }
        }
    }
    Ok(Compiled { template: Template { parts: quotes(parts), motions: motion::motions(source) }, warnings })
}

/// The parts with a [`Part::Quote`] wherever what a render fills in moves
/// into the quoted argument of a tag or out of it. The markup of the admin is
/// read whole, as `text::tag_at` reads it, with one character in place of
/// each part a render fills: a `<` that opens no tag starts no argument. A
/// tag inside such an argument is not read: only the outer quotes count.
fn quotes(parts: Vec<Part>) -> Vec<Part> {
    let mut chars: Vec<char> = Vec::new();
    // Where the filled parts stand among the characters, in their order.
    let mut filled = Vec::new();
    for part in &parts {
        match part {
            Part::Markup(markup) => chars.extend(markup.chars()),
            _ => {
                filled.push(chars.len());
                chars.push(' ');
            }
        }
    }
    // The quote around each filled part.
    let mut around = vec![None; filled.len()];
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        if c == '\\' && matches!(chars.get(i + 1), Some('<' | '\\')) {
            i += 2;
            continue;
        }
        let Some((end, _)) = (c == '<').then(|| tag_at(&chars, i)).flatten() else {
            i += 1;
            continue;
        };
        let mut quote = None;
        let mut j = i + 1;
        while j < end {
            match (quote, chars.get(j).copied()) {
                (Some(_), Some('\\')) => j += 1,
                (Some(open), Some(c)) if c == open => quote = None,
                (None, Some(c @ ('\'' | '"'))) => quote = Some(c),
                _ => {}
            }
            if let Ok(n) = filled.binary_search(&j)
                && let Some(slot) = around.get_mut(n)
            {
                *slot = quote;
            }
            j += 1;
        }
        i = end + 1;
    }
    let (mut marked, mut around) = (None, around.into_iter());
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        if !matches!(part, Part::Markup(_)) {
            let quote = around.next().flatten();
            if quote != marked {
                out.push(Part::Quote(quote));
                marked = quote;
            }
        }
        out.push(part);
    }
    out
}

/// Characters PumpkinPIE takes in the argument of a placeholder.
fn pie_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | ':' | '/')
}

/// Whether a placeholder stands in `<style:…>`: the markup before it ends
/// with `<style:`, not escaped, and the literal after it starts with `>`.
/// Both are taken off.
fn style_tag(parts: &mut [Part], next: Option<&mut Segment>) -> bool {
    const OPEN: &str = "<style:";
    let (Some(Part::Markup(before)), Some(Segment::Literal(after))) = (parts.last_mut(), next) else { return false };
    let Some(at) = before.len().checked_sub(OPEN.len()) else { return false };
    let opens = before.get(at..).is_some_and(|tail| tail.eq_ignore_ascii_case(OPEN));
    let escapes = before.get(..at).unwrap_or_default().chars().rev().take_while(|c| *c == '\\').count();
    let Some(rest) = after.strip_prefix('>').filter(|_| opens && escapes % 2 == 0) else { return false };
    *after = rest.to_string();
    before.truncate(at);
    true
}

/// Markup with every `<img:name>` taken out as an image and every
/// `</style>` as the end of a style.
fn literal(text: &str, glyphs: &BTreeMap<String, char>, parts: &mut Vec<Part>) {
    let chars: Vec<char> = text.chars().collect();
    let mut markup = String::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let part = (c == '<').then(|| tag_at(&chars, i)).flatten().and_then(|(end, body)| {
            if body.eq_ignore_ascii_case("/style") {
                return Some((end, Part::StyleEnd));
            }
            match split_args(&body).as_slice() {
                [tag, name] if tag.eq_ignore_ascii_case("img") && !name.is_empty() => {
                    let glyph = glyphs.get(name).map(|c| glyph_markup(*c));
                    Some((end, Part::Image { name: name.clone(), glyph: glyph.unwrap_or_default() }))
                }
                _ => None,
            }
        });
        match part {
            Some((end, part)) => {
                if !markup.is_empty() {
                    parts.push(Part::Markup(std::mem::take(&mut markup)));
                }
                parts.push(part);
                i = end + 1;
            }
            None => {
                if c == '\\'
                    && let Some(&next) = chars.get(i + 1)
                {
                    markup.push(c);
                    markup.push(next);
                    i += 2;
                    continue;
                }
                markup.push(c);
                i += 1;
            }
        }
    }
    if !markup.is_empty() {
        parts.push(Part::Markup(markup));
    }
}

//! `<gradient:color:color[:…][:phase]>…</gradient>`: the characters between
//! the tags in colors from the first to the last. After the phase may come
//! `flow=<time>`, or `sweep=<time>` and maybe `every=<time>`: the gradient
//! moves by itself ([`super::motion`]); a text no render settled shows it
//! standing in its phase. The parser of `pumbo-text`
//! does not know the tag, so [`expand`] gives each character that shows a
//! `<color:…>` of its own, in the text that goes to a client, after values
//! and slots are in it. A tag counts for nothing and an escaped character for
//! one; a color inside a gradient does not show, a decoration does, and a
//! character of the private use areas (an image) keeps its own color. The
//! phase moves the gradient along the text and back: 0 is the gradient as
//! written, 1 the same backwards, 2 as written again. `<reset>` ends every
//! open gradient. A gradient inside another colors its own characters, and
//! the outer one goes on around them as around an image. A text
//! that would grow past [`MAX_BYTES`] gets the first color of each gradient
//! instead. A gradient with fewer than two colors stays as written.

use pumbo_text::Color;

use super::motion::duration_ms;
use super::rules::{MAX_BYTES, MAX_HOVER_DEPTH, private_use};
use super::{split_args, tag_at};

/// The markup with every gradient expanded.
pub fn expand(markup: &str) -> String {
    if !has_gradient(markup) {
        return markup.to_string();
    }
    let full = walk(markup, false, 0);
    if full.len() <= MAX_BYTES { full } else { walk(markup, true, 0) }
}

fn has_gradient(markup: &str) -> bool {
    markup.as_bytes().windows(9).any(|w| w.eq_ignore_ascii_case(b"<gradient"))
}

/// The gradient tags of the markup of an admin, hover texts too, that are
/// no gradient and would show as written. A tag with a placeholder or a slot
/// in it is whole only in a render, so it is left out.
pub fn unread(markup: &str) -> Vec<String> {
    let mut out = Vec::new();
    unread_at(markup, 0, &mut out);
    out
}

fn unread_at(markup: &str, depth: usize, out: &mut Vec<String>) {
    let chars: Vec<char> = markup.chars().collect();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        if c == '\\' {
            i += if matches!(chars.get(i + 1), Some('<' | '\\')) { 2 } else { 1 };
            continue;
        }
        let Some((end, body)) = (c == '<').then(|| tag_at(&chars, i)).flatten() else {
            i += 1;
            continue;
        };
        let args = split_args(&body);
        let named = |n: usize, name: &str| args.get(n).is_some_and(|a| a.eq_ignore_ascii_case(name));
        if named(0, "gradient") && !body.contains(['%', '{']) && Gradient::parse(&body).is_none() {
            out.push(chars.get(i..=end).unwrap_or_default().iter().collect());
        } else if named(0, "hover") && named(1, "show_text") && args.len() > 2 && depth < MAX_HOVER_DEPTH {
            unread_at(&args.get(2..).unwrap_or_default().join(":"), depth + 1, out);
        }
        i = end + 1;
    }
}

pub(super) struct Gradient {
    pub(super) colors: Vec<u32>,
    pub(super) phase: f64,
    pub(super) moves: Option<Moves>,
}

/// How a gradient moves by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Moves {
    /// `flow=<time>`: the phase grows by one in this time.
    Flow(u64),
    /// `sweep=<time>`: the first color runs through the text in `run_ms`,
    /// again after `every_ms` from the start of the run (0: at once).
    Sweep { run_ms: u64, every_ms: u64 },
}

impl Moves {
    /// The words after the colors and the phase: none, `flow=<time>`, or
    /// `sweep=<time>` and maybe `every=<time>`; `None` for anything else.
    fn parse(words: &[String]) -> Option<Option<Moves>> {
        let time = |word: &String, key: &str| word.trim().strip_prefix(key).and_then(duration_ms);
        Some(match words {
            [] => None,
            [one] => match time(one, "flow=") {
                Some(ms) => Some(Moves::Flow(ms)),
                None => Some(Moves::Sweep { run_ms: time(one, "sweep=")?, every_ms: 0 }),
            },
            [sweep, every] => Some(Moves::Sweep { run_ms: time(sweep, "sweep=")?, every_ms: time(every, "every=")? }),
            _ => return None,
        })
    }
}

impl Gradient {
    /// From the text between `<` and `>`: two colors or more, a phase, and
    /// how it moves, in this order.
    pub(super) fn parse(body: &str) -> Option<Gradient> {
        let args = split_args(body);
        let (name, rest) = args.split_first()?;
        if !name.eq_ignore_ascii_case("gradient") {
            return None;
        }
        let color = |arg: &String| Color::parse(&arg.trim().to_ascii_lowercase()).map(Color::rgb);
        let colors: Vec<u32> = rest.iter().map_while(color).collect();
        let rest = rest.get(colors.len()..).unwrap_or_default();
        let (phase, words) = match rest.split_first() {
            Some((first, words)) if let Ok(phase) = first.trim().parse::<f64>() => (phase, words),
            _ => (0.0, rest),
        };
        let moves = Moves::parse(words)?;
        (colors.len() >= 2 && phase.is_finite()).then_some(Gradient { colors, phase, moves })
    }

    /// The color at `t`, 0 for the first character and 1 for the last.
    fn at(&self, t: f64) -> u32 {
        let v = (t + self.phase).rem_euclid(2.0);
        let v = if v > 1.0 { 2.0 - v } else { v };
        let steps = self.colors.len().saturating_sub(1).max(1);
        let s = v * steps as f64;
        let i = (s.floor() as usize).min(steps - 1);
        let from = self.colors.get(i).copied().unwrap_or_default();
        let to = self.colors.get(i + 1).copied().unwrap_or(from);
        let f = s - i as f64;
        let channel = |shift: u32| {
            let (a, b) = (f64::from((from >> shift) & 0xFF), f64::from((to >> shift) & 0xFF));
            ((a + (b - a) * f).round() as u32).min(0xFF) << shift
        };
        channel(16) | channel(8) | channel(0)
    }

    /// The pieces of the text it covers, each character that shows in its color.
    fn paint(&self, pieces: &[(bool, String)], first: bool, out: &mut String) {
        if first {
            let color = self.colors.first().copied().unwrap_or_default();
            out.push_str(&format!("<color:#{color:06x}>"));
            pieces.iter().for_each(|(_, piece)| out.push_str(piece));
            out.push_str("</color>");
            return;
        }
        let shown = pieces.iter().filter(|(shows, _)| *shows).count();
        let mut k = 0;
        for (shows, piece) in pieces {
            if !shows {
                out.push_str(piece);
                continue;
            }
            let t = if shown > 1 { k as f64 / (shown - 1) as f64 } else { 0.0 };
            out.push_str(&format!("<color:#{:06x}>{piece}</color>", self.at(t)));
            k += 1;
        }
    }
}

/// The gradients that are open, the innermost last, each with the pieces it
/// covers so far: whether a piece shows, and its markup.
type Open = Vec<(Gradient, Vec<(bool, String)>)>;

/// `first`: the first color of each gradient, for a text that would grow too long.
fn walk(markup: &str, first: bool, depth: usize) -> String {
    let chars: Vec<char> = markup.chars().collect();
    let mut out = String::with_capacity(markup.len());
    let mut open: Open = Vec::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        // A piece that shows or not; an escaped character is one with its backslash.
        let (shows, piece) = if c == '<'
            && let Some((end, body)) = tag_at(&chars, i)
        {
            let tag: String = chars.get(i..=end).unwrap_or_default().iter().collect();
            i = end + 1;
            if let Some(gradient) = Gradient::parse(&body) {
                open.push((gradient, Vec::new()));
                continue;
            }
            // A `</gradient>` that closes nothing stays, and so does `<reset>`
            // after it ended every gradient.
            if body.eq_ignore_ascii_case("/gradient") && !open.is_empty() {
                close(&mut open, first, &mut out);
                continue;
            }
            if body.eq_ignore_ascii_case("reset") {
                while !open.is_empty() {
                    close(&mut open, first, &mut out);
                }
            }
            (false, hover(&body, first, depth).unwrap_or(tag))
        } else {
            let piece = match chars.get(i + 1) {
                Some(&next @ ('<' | '\\')) if c == '\\' => format!("\\{next}"),
                _ => c.to_string(),
            };
            i += piece.chars().count();
            (!private_use(c), piece)
        };
        match open.last_mut() {
            Some((_, pieces)) => pieces.push((shows, piece)),
            None => out.push_str(&piece),
        }
    }
    while !open.is_empty() {
        close(&mut open, first, &mut out);
    }
    out
}

/// Ends the innermost open gradient. Its characters keep their colors, so in
/// the gradient around it they count for nothing, like an image.
fn close(open: &mut Open, first: bool, out: &mut String) {
    let Some((gradient, pieces)) = open.pop() else { return };
    let mut painted = String::new();
    gradient.paint(&pieces, first, &mut painted);
    match open.last_mut() {
        Some((_, outer)) => outer.push((false, painted)),
        None => out.push_str(&painted),
    }
}

/// A hover text with its own gradients expanded.
fn hover(body: &str, first: bool, depth: usize) -> Option<String> {
    let args = split_args(body);
    let named = |n: usize, name: &str| args.get(n).is_some_and(|a| a.eq_ignore_ascii_case(name));
    if !named(0, "hover") || !named(1, "show_text") || depth >= MAX_HOVER_DEPTH {
        return None;
    }
    let text = args.get(2..).unwrap_or_default().join(":");
    let inner = has_gradient(&text).then(|| walk(&text, first, depth + 1))?;
    Some(format!("<hover:show_text:'{}'>", inner.replace('\\', "\\\\").replace('\'', "\\'")))
}

#[cfg(test)]
pub(crate) mod tests {
    use pumbo_text::{Color, Component, Content, HoverEvent};

    use crate::api::Text;

    /// Every character of a text with its color and whether it is bold.
    pub(crate) fn colors(text: &Text) -> Vec<(char, Option<u32>, bool)> {
        let mut out = Vec::new();
        walk(text.component(), &mut out);
        out
    }

    fn walk(c: &Component, out: &mut Vec<(char, Option<u32>, bool)>) {
        if let Content::Text(t) = &c.content {
            out.extend(t.chars().map(|ch| (ch, c.style.color.map(Color::rgb), c.style.bold == Some(true))));
        }
        c.extra.iter().for_each(|child| walk(child, out));
    }

    #[test]
    fn gradient_colors_each_visible_character() {
        let t = Text::new("x<gradient:#ff0000:#0000FF>a\\<<bold>b</bold> c</gradient>y").expect("a text");
        assert_eq!(t.plain(), "xa<b cy");
        // Five characters between the tags, from red to blue; a tag counts for nothing.
        let wanted = [
            ('x', None, false),
            ('a', Some(0xFF0000), false),
            ('<', Some(0xBF0040), false),
            ('b', Some(0x800080), true),
            (' ', Some(0x4000BF), false),
            ('c', Some(0x0000FF), false),
            ('y', None, false),
        ];
        assert_eq!(colors(&t), wanted);
        // Names of colors, more than two of them, and a phase: 1 runs the gradient backwards.
        let t = Text::new("<gradient:red:gold:green:1>abc").expect("a text");
        let rgb: Vec<Option<u32>> = colors(&t).into_iter().map(|(_, rgb, _)| rgb).collect();
        assert_eq!(rgb, [Some(0x55FF55), Some(0xFFAA00), Some(0xFF5555)]);
        // A gradient with one color, or with a word that is no color, stays as written.
        for bad in ["<gradient:#ff0000>ab</gradient>", "<gradient:#ff0000:nope>ab</gradient>"] {
            assert_eq!(Text::new(bad).expect("a text").plain(), bad);
        }
        // An image keeps its color and counts for nothing; `<reset>` ends a gradient.
        let t = Text::new("<gradient:#ff0000:#0000ff>a\u{E001}b<reset>c").expect("a text");
        let wanted = [('a', Some(0xFF0000), false), ('\u{E001}', None, false), ('b', Some(0x0000FF), false)];
        assert_eq!(colors(&t), [&wanted[..], &[('c', None, false)]].concat());
        // A hover text has gradients of its own.
        let t = Text::new("<hover:show_text:'<gradient:#ff0000:#0000ff>ab'>x").expect("a text");
        let Some(HoverEvent::ShowText(hover)) = &t.component().style.hover_event else { panic!("no hover: {t:?}") };
        let mut shown = Vec::new();
        walk(hover, &mut shown);
        assert_eq!(shown, [('a', Some(0xFF0000), false), ('b', Some(0x0000FF), false)]);
    }

    #[test]
    fn gradient_inside_a_gradient_keeps_the_outer_one() {
        let t = Text::new("<gradient:#ff0000:#0000ff><gradient:#00ff00:#00ffff>VIP</gradient> Alfa</gradient>!")
            .expect("a text");
        assert_eq!(t.plain(), "VIP Alfa!");
        let wanted = [
            ('V', Some(0x00FF00), false),
            ('I', Some(0x00FF80), false),
            ('P', Some(0x00FFFF), false),
            // The inner gradient counts for nothing in the outer one, like an image.
            (' ', Some(0xFF0000), false),
            ('A', Some(0xBF0040), false),
            ('l', Some(0x800080), false),
            ('f', Some(0x4000BF), false),
            ('a', Some(0x0000FF), false),
            ('!', None, false),
        ];
        assert_eq!(colors(&t), wanted);
        // `<reset>` ends every gradient that is open.
        let t = Text::new("<gradient:#ff0000:#0000ff>a<gradient:#00ff00:#00ffff>b<reset>c").expect("a text");
        assert_eq!(colors(&t), [('a', Some(0xFF0000), false), ('b', Some(0x00FF00), false), ('c', None, false)]);
    }

    #[test]
    fn long_gradient_keeps_its_first_color() {
        // 300 characters fit in 8 KiB with a color each, 400 do not.
        for (n, last) in [(300, 0x0000FF), (400, 0xFF0000)] {
            let t = Text::new(&format!("<gradient:#ff0000:#0000ff>{}</gradient>", "a".repeat(n))).expect("a text");
            let shown = colors(&t);
            assert_eq!(shown.len(), n);
            assert_eq!(shown.first().and_then(|c| c.1), Some(0xFF0000), "{n}");
            assert_eq!(shown.last().and_then(|c| c.1), Some(last), "{n}");
        }
    }
}

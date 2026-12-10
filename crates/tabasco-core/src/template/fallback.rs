//! `%placeholder|fallback%`: the text a placeholder shows while it has no
//! value. The parser of `pumbo-text` does not know `|` (a name with it is no
//! placeholder, and after an argument the fallback would join the argument),
//! so fallbacks leave the text of the admin before its codes become tags.
//! Each is kept by the number of its placeholder, counted the way the parser
//! counts them.

use std::collections::BTreeMap;

use pumbo_text::template::{Segment, Template as Parsed};

/// A text of an admin with its fallbacks taken out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Split {
    /// The text with `%placeholder%` in place of each `%placeholder|fallback%`.
    pub text: String,
    /// The fallbacks, by the number of their placeholder.
    pub fallbacks: BTreeMap<usize, String>,
    /// How many placeholders the text has.
    pub count: usize,
}

/// Reads `%` the way the parser does: `%%` is a sign, `%…%` around a
/// placeholder is one, any other `%` is a sign. The first `|` after a
/// placeholder starts its fallback, which ends at the next `%`.
pub fn split(source: &str) -> Split {
    let mut split = Split { text: String::with_capacity(source.len()), fallbacks: BTreeMap::new(), count: 0 };
    let mut rest = source;
    while let Some(at) = rest.find('%') {
        let (before, tail) = rest.split_at(at);
        split.text.push_str(before);
        let body = tail.get(1..).unwrap_or_default();
        if let Some(after) = body.strip_prefix('%') {
            split.text.push_str("%%");
            rest = after;
            continue;
        }
        let read = body.split_once('%').and_then(|(inner, after)| match inner.split_once('|') {
            Some((head, fallback)) if placeholder(head) => Some((head, Some(fallback), after)),
            _ => placeholder(inner).then_some((inner, None, after)),
        });
        let Some((head, fallback, after)) = read else {
            split.text.push('%');
            rest = body;
            continue;
        };
        if let Some(fallback) = fallback {
            split.fallbacks.insert(split.count, fallback.to_string());
        }
        split.count += 1;
        split.text.push_str(&format!("%{head}%"));
        rest = after;
    }
    split.text.push_str(rest);
    split
}

/// Whether the parser reads `%inner%` as a placeholder.
fn placeholder(inner: &str) -> bool {
    let parsed = Parsed::parse(&format!("%{inner}%"));
    matches!(parsed.as_ref().map(|t| t.segments.as_slice()), Ok([Segment::Placeholder(_)]))
}

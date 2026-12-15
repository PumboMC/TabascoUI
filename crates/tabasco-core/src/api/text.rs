//! Text that a vanilla client always takes.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::sync::{Arc, Mutex};

use pumbo_text::Component;

pub use crate::text::codes::to_tags;
pub use crate::text::quote;
pub use crate::text::rules::{MAX_BYTES, link_ok, private_use};
use crate::text::{gradient, rules, sanitize};

/// Text with tags (the MiniMessage subset of `pumbo-text`, and
/// `<gradient>`), parsed once. The only way to make one is [`Text::new`],
/// which holds the text to the rules of a 26.3 client: a tag that breaks one
/// shows as written. A clone shares the parsed text, and the same markup made
/// again soon after is found instead of parsed: the frames of an animation
/// come back in turn.
#[derive(Clone)]
pub struct Text(Arc<Parsed>);

struct Parsed {
    markup: String,
    component: Component,
    /// Of the markup, made once.
    digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextError {
    /// Bytes of the markup; the limit is 8 KiB.
    TooLong(usize),
    /// The parsed text breaks a rule of the client (a parser and a rule that
    /// disagree; the tags of such a text are not shown either).
    Refused(String),
}

/// Texts in one generation of the known ones at most.
const GENERATION: usize = 2_048;

/// A fixed hasher: the known texts need no random keys from the host.
type Plain = BuildHasherDefault<DefaultHasher>;

/// Texts made lately, by the markup they came from, in two generations: a
/// text asked for again while its generation lasts stays, the rest goes with
/// the older generation.
struct Known {
    young: HashMap<String, Text, Plain>,
    old: HashMap<String, Text, Plain>,
}

impl Known {
    const fn new() -> Known {
        Known { young: HashMap::with_hasher(Plain::new()), old: HashMap::with_hasher(Plain::new()) }
    }

    fn get(&mut self, markup: &str) -> Option<Text> {
        if let Some(text) = self.young.get(markup) {
            return Some(text.clone());
        }
        let (markup, text) = self.old.remove_entry(markup)?;
        self.put(markup, text.clone());
        Some(text)
    }

    fn put(&mut self, markup: String, text: Text) {
        if self.young.len() >= GENERATION {
            self.old = std::mem::take(&mut self.young);
        }
        self.young.insert(markup, text);
    }
}

/// One store for the whole plugin: a `static`, as on wasm32-wasip3 every
/// call into the plugin starts with thread-locals of its own. Its lock is
/// only tried, never waited for: a text made while it is taken is parsed.
#[cfg(not(test))]
static KNOWN: Mutex<Known> = Mutex::new(Known::new());

// Tests run in parallel threads: each one keeps its own store.
#[cfg(test)]
thread_local! {
    static KNOWN: Mutex<Known> = const { Mutex::new(Known::new()) };
}

/// Runs `f` on the known texts (in a test, those of its thread); `None` when taken.
fn known<R>(f: impl FnOnce(&mut Known) -> R) -> Option<R> {
    #[cfg(not(test))]
    return KNOWN.try_lock().ok().map(|mut known| f(&mut known));
    #[cfg(test)]
    KNOWN.with(|known| known.try_lock().ok().map(|mut known| f(&mut known)))
}

impl Text {
    pub fn new(markup: &str) -> Result<Text, TextError> {
        if markup.len() > rules::MAX_BYTES {
            return Err(TextError::TooLong(markup.len()));
        }
        if let Some(text) = known(|known| known.get(markup)).flatten() {
            return Ok(text);
        }
        let text = Text::parse(markup)?;
        known(|known| known.put(markup.to_string(), text.clone()));
        Ok(text)
    }

    fn parse(markup: &str) -> Result<Text, TextError> {
        let (markup, _) = sanitize(markup);
        if markup.len() > rules::MAX_BYTES {
            return Err(TextError::TooLong(markup.len()));
        }
        // A gradient becomes a color for each character only here, so texts
        // joined from texts (the lines of a header) expand it as a whole.
        let component = pumbo_text::parse_mini(&gradient::expand(&markup));
        rules::check(&component).map_err(TextError::Refused)?;
        let mut hasher = DefaultHasher::new();
        markup.hash(&mut hasher);
        Ok(Text(Arc::new(Parsed { digest: hasher.finish(), markup, component })))
    }

    /// The markup after the check, gradients as written; equal markup is an
    /// equal text.
    pub fn markup(&self) -> &str {
        &self.0.markup
    }

    /// A digest of the markup, made with the text: equal markup gives an
    /// equal digest.
    pub fn digest(&self) -> u64 {
        self.0.digest
    }

    pub fn component(&self) -> &Component {
        &self.0.component
    }

    /// The text without tags.
    pub fn plain(&self) -> String {
        self.0.component.plain_text()
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Text) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || (self.0.digest == other.0.digest && self.0.markup == other.0.markup)
    }
}

impl std::fmt::Debug for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Text").field("markup", &self.0.markup).field("component", &self.0.component).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_that_comes_back_is_not_parsed_again() {
        let frames = ["<gradient:#ff0000:#0000ff>Pumbo</gradient>", "&6Pumbo", "<bold>Pumbo"];
        let first: Vec<Text> = frames.iter().map(|f| Text::new(f).expect("a text")).collect();
        for _ in 0..3 {
            for (frame, text) in frames.iter().zip(&first) {
                let again = Text::new(frame).expect("a text");
                assert!(Arc::ptr_eq(&again.0, &text.0), "{frame} parsed again");
            }
        }
        // A text used again after a generation went is still found, parsed or not, as an equal text.
        for i in 0..3 * GENERATION {
            let _ = Text::new(&format!("line {i}"));
        }
        assert_eq!(Text::new(frames[1]), Ok(first[1].clone()));
    }

    #[test]
    fn known_texts_stay_within_two_generations() {
        for i in 0..5 * GENERATION {
            let _ = Text::new(&format!("<red>{i}"));
        }
        let held = known(|known| known.young.len() + known.old.len()).unwrap_or_default();
        assert!(held <= 2 * GENERATION, "{held}");
    }
}

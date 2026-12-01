//! Text that a vanilla client always takes.

use pumbo_text::Component;

pub use crate::text::codes::to_tags;
pub use crate::text::rules::{MAX_BYTES, link_ok, private_use};
use crate::text::{gradient, rules, sanitize};

/// Text with tags (the MiniMessage subset of `pumbo-text`, and
/// `<gradient>`), parsed once. The only way to make one is [`Text::new`],
/// which holds the text to the rules of a 26.3 client: a tag that breaks one
/// shows as written.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    markup: String,
    component: Component,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextError {
    /// Bytes of the markup; the limit is 8 KiB.
    TooLong(usize),
    /// The parsed text breaks a rule of the client (a parser and a rule that
    /// disagree; the tags of such a text are not shown either).
    Refused(String),
}

impl Text {
    pub fn new(markup: &str) -> Result<Text, TextError> {
        if markup.len() > rules::MAX_BYTES {
            return Err(TextError::TooLong(markup.len()));
        }
        let (markup, _) = sanitize(markup);
        if markup.len() > rules::MAX_BYTES {
            return Err(TextError::TooLong(markup.len()));
        }
        // A gradient becomes a color for each character only here, so texts
        // joined from texts (the lines of a header) expand it as a whole.
        let component = pumbo_text::parse_mini(&gradient::expand(&markup));
        rules::check(&component).map_err(TextError::Refused)?;
        Ok(Text { markup, component })
    }

    /// The markup after the check, gradients as written; equal markup is an
    /// equal text.
    pub fn markup(&self) -> &str {
        &self.markup
    }

    pub fn component(&self) -> &Component {
        &self.component
    }

    /// The text without tags.
    pub fn plain(&self) -> String {
        self.component.plain_text()
    }
}

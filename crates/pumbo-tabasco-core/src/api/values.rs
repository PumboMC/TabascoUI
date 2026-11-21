//! Values of placeholders: the questions the core asks a platform and the
//! answers that come back.

use super::player::PlayerId;
pub use crate::template::Placeholder;

/// A question for the value of a placeholder, for one player or for everyone.
#[derive(Debug, Clone, PartialEq)]
pub struct ValueRequest {
    pub placeholder: Placeholder,
    /// `None` for a placeholder with one value for all (`server_*`).
    pub player: Option<PlayerId>,
    /// Only quiet watches use it: a missing source is no news for the log.
    pub quiet: bool,
}

/// The answer to one question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueReply {
    Value(String),
    /// Nobody knows the placeholder: it shows as written.
    Unresolved,
    /// The source failed: the last value stays, and without one the
    /// placeholder is unresolved.
    Failed,
    /// The source has no answer yet (PumboPerms behind a proxy before the data
    /// of the player arrived): asked again after a second, and a text waits
    /// instead of showing the placeholder. A value already shown stays.
    Later,
}

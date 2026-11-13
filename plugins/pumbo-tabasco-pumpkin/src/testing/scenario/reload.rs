//! An actor for the owner: `/ui reload` with one of a few configurations,
//! between the acts of players. A broken one changes nothing.

use pumbo_tabasco_core::api::config::Candidate;

use super::Stack;
use crate::driver::state::with;

/// Texts of `config.toml`; the last one has an error.
pub const CONFIGS: [&str; 3] = ["", "language = \"pl\"\n", "[performance]\nmax-ms-per-tick = 0\n"];

impl Stack {
    pub fn reload(&mut self, which: usize) {
        let text = CONFIGS.get(which).copied().unwrap_or_default();
        let candidate = Candidate::from_texts([("config.toml".to_string(), text.to_string())]);
        let result = with(&self.state, &mut self.host, |s| s.core.commit(candidate).is_ok());
        assert_eq!(result, Some(which + 1 < CONFIGS.len()), "reload of {text:?}");
    }
}

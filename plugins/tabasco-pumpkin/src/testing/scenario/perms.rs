//! An actor for PumboPerms: it is loaded, answers `proxy-rules`, is busy or
//! is gone while players play.

use super::Stack;
use crate::testing::fake_perms::{FakePerms, PermsMode};

impl Stack {
    /// PumboPerms in `mode`, or not loaded (`None`).
    pub fn perms(&mut self, mode: Option<PermsMode>) {
        match (mode, self.host.perms.as_mut()) {
            (None, _) => self.host.perms = None,
            (Some(mode), Some(perms)) => perms.mode = mode,
            (Some(mode), None) => self.host.perms = Some(FakePerms { mode, ..FakePerms::default() }),
        }
    }
}

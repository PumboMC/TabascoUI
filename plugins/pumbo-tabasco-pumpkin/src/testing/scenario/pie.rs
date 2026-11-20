//! An actor for PumpkinPIE: it is loaded, unloaded or answers with errors
//! while players play.

use super::Stack;
use crate::testing::fake_pie::{FakePie, PieMode};

impl Stack {
    /// PumpkinPIE is loaded (with a ping for everyone), fails, or is gone.
    pub fn pie(&mut self, mode: Option<PieMode>) {
        match (mode, self.host.pie.as_mut()) {
            (None, _) => self.host.pie = None,
            (Some(mode), Some(pie)) => pie.mode = mode,
            (Some(mode), None) => self.host.pie = Some(FakePie { mode, ..FakePie::with(&[("%player_ping%", "5")]) }),
        }
    }
}

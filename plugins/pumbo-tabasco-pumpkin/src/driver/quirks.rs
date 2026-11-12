//! Workarounds for bugs of the server, by Pumpkin version (`ARCHITEKTURA`
//! §11). One that does no harm on a fixed server runs always; the others have
//! two lists: versions on which our live check saw the bug, and versions on
//! which it saw the fix.

use pumbo_tabasco_core::api::Caps;

const V021: &str = "0.2.1+26.3-26.51";
const V022: &str = "0.2.2+26.3-26.60";

/// A workaround whose need depends on the version of Pumpkin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quirk {
    pub name: &'static str,
    /// Versions on which the bug was seen.
    pub broken: &'static [&'static str],
    /// Versions on which the fix was seen.
    pub fixed: &'static [&'static str],
}

/// After a world change the names of the new world are lost (T7); the name of
/// the traveller goes again on every version.
pub const RESEND_TAB_NAMES: Quirk = Quirk { name: "resend_tab_names", broken: &[V021, V022], fixed: &[] };

impl Quirk {
    /// Whether the workaround runs on `version`.
    pub fn on(&self, version: &str) -> bool {
        !self.fixed.contains(&version)
    }
}

/// What Pumpkin `version` shows, with the flags of its bugs.
pub fn caps(version: &str) -> Caps {
    Caps { tab_names_lost_on_world_change: RESEND_TAB_NAMES.on(version), ..Caps::pumpkin() }
}

//! Workarounds for bugs of the server, by Pumpkin version. One that does no
//! harm on a fixed server runs always; the others have
//! two lists: versions on which our live check saw the bug, and versions on
//! which it saw the fix. A version on neither list, or one that cannot be
//! read, behaves like the newest version on a list.

use tabasco_core::api::Caps;

const V021: &str = "0.2.1+26.3-26.51";
const V022: &str = "0.2.2+26.3-26.60";
const V030: &str = "0.3.0+26.4-26.70";

/// A workaround whose need depends on the version of Pumpkin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quirk {
    pub name: &'static str,
    /// Versions on which the bug was seen.
    pub broken: &'static [&'static str],
    /// Versions on which the fix was seen.
    pub fixed: &'static [&'static str],
}

/// The server never sends the ping of a player again after the join.
pub const OWN_TAB_LATENCY: Quirk = Quirk { name: "own_tab_latency", broken: &[V021, V022, V030], fixed: &[] };
/// After a world change the names of the new world are lost; the name of
/// the traveller goes again on every version.
pub const RESEND_TAB_NAMES: Quirk = Quirk { name: "resend_tab_names", broken: &[V021, V022, V030], fixed: &[] };

/// After a world change the traveller keeps the entries of the old world, also
/// of players who leave the server; removed only with the key
/// `clean-stale-entries`, through a call that waits for a client.
pub const STALE_ENTRIES: Quirk = Quirk { name: "stale_entries", broken: &[V021, V022, V030], fixed: &[] };

/// Every workaround that depends on the version.
pub const ALL: [Quirk; 3] = [OWN_TAB_LATENCY, RESEND_TAB_NAMES, STALE_ENTRIES];

/// `(0, 2, 1)` of `0.2.1+26.3-26.51`.
fn number(version: &str) -> Option<(u32, u32, u32)> {
    let mut parts = version.split(['+', '-']).next()?.split('.').map(|p| p.parse::<u32>().ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

/// The newest of `versions`.
fn newest<'a>(versions: impl Iterator<Item = &'a &'static str>) -> Option<&'static str> {
    versions.copied().max_by_key(|v| number(v))
}

impl Quirk {
    /// Whether the workaround runs on `version`.
    pub fn on(&self, version: &str) -> bool {
        if self.broken.contains(&version) {
            return true;
        }
        let last = newest(self.broken.iter().chain(self.fixed));
        !self.fixed.contains(&version) && !last.is_some_and(|v| self.fixed.contains(&v))
    }
}

/// What Pumpkin `version` shows, with the flags of its bugs.
pub fn caps(version: &str) -> Caps {
    Caps { tab_names_lost_on_world_change: RESEND_TAB_NAMES.on(version), ..Caps::pumpkin() }
}

/// The workarounds of the Pumpkin the plugin runs on, chosen at the start.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Workarounds {
    /// The names of those that run.
    pub active: Vec<&'static str>,
    /// For a version no live check saw: the version whose workarounds apply.
    pub like: Option<&'static str>,
    warned: bool,
}

impl Workarounds {
    pub fn new(version: &str) -> Workarounds {
        let known = ALL.iter().any(|q| q.broken.contains(&version) || q.fixed.contains(&version));
        let like = if known { None } else { newest(ALL.iter().flat_map(|q| q.broken.iter().chain(q.fixed))) };
        let active = ALL.iter().filter(|q| q.on(version)).map(|q| q.name).collect();
        Workarounds { active, like, warned: false }
    }

    pub fn has(&self, quirk: &Quirk) -> bool {
        self.active.contains(&quirk.name)
    }

    /// The line for the log about a version nobody checked; the first call only.
    pub fn warning(&mut self, version: &str) -> Option<String> {
        let like = self.like.filter(|_| !std::mem::replace(&mut self.warned, true))?;
        Some(format!("TabascoUI was not checked on Pumpkin {version}; it works around the bugs of {like}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_version_follows_the_last_known_one() {
        let fixed_later = Quirk { name: "x", broken: &["0.2.1+26.3-26.51"], fixed: &["0.2.2+26.3-26.60"] };
        for (version, on) in
            [("0.2.1+26.3-26.51", true), ("0.2.2+26.3-26.60", false), ("0.2.3+26.4-1", false), ("nonsense", false)]
        {
            assert_eq!(fixed_later.on(version), on, "{version}");
        }
        for version in ["0.3.1+26.5-1", "nonsense", ""] {
            assert!(RESEND_TAB_NAMES.on(version), "{version}");
            assert_eq!(Workarounds::new(version).like, Some(V030));
        }
        assert_eq!(Workarounds::new(V021).like, None);
    }

    #[test]
    fn unknown_version_warns_once() {
        let mut unknown = Workarounds::new("0.3.1+26.5-1");
        let line = unknown.warning("0.3.1+26.5-1").expect("a warning");
        assert!(line.contains("0.3.1+26.5-1") && line.contains(V030), "{line}");
        assert_eq!(unknown.warning("0.3.1+26.5-1"), None);
        assert_eq!(Workarounds::new(V030).warning(V030), None);
    }
}

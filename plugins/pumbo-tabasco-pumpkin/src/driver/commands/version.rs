//! `/pt version`: the plugin version, the Pumpkin it runs on and the
//! workarounds that version needs.

use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::style;

use crate::driver::NAME;
use crate::driver::quirks::Workarounds;

/// `pumpkin` is the version the server reports (`0.2.1+26.3-26.51`).
pub fn reply(lang: &Lang, pumpkin: &str) -> Text {
    let quirks = Workarounds::new(pumpkin);
    let mut active = if quirks.active.is_empty() { "-".to_string() } else { quirks.active.join(", ") };
    if let Some(like) = quirks.like {
        active.push_str(&format!(" ({})", lang.fmt("version-like", &[like])));
    }
    let rows =
        [(lang.get("version-platform"), format!("Pumpkin {pumpkin}")), (lang.get("version-workarounds"), active)];
    style::version(NAME, style::BRAND, env!("CARGO_PKG_VERSION"), rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_lists_the_active_workarounds() {
        let lang = crate::driver::lang("en");
        let text = reply(&lang, "0.2.1+26.3-26.51").plain();
        assert!(text.contains("Workarounds: own_tab_latency, resend_tab_names"), "{text}");
        let text = reply(&lang, "0.2.9+26.5-1").plain();
        assert!(text.contains("as on 0.2.2+26.3-26.60"), "{text}");
    }
}

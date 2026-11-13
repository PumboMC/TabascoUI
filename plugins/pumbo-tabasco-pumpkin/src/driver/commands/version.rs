//! `/ui version`: the plugin version, the Pumpkin it runs on, the
//! workarounds that version needs and the state of PumpkinPIE.

use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::style;

use crate::driver::NAME;
use crate::driver::pie_link::Seen;
use crate::driver::quirks::Workarounds;

/// `pumpkin` is the version the server reports (`0.2.1+26.3-26.51`).
pub fn reply(lang: &Lang, pumpkin: &str, pie: &Seen) -> Text {
    let quirks = Workarounds::new(pumpkin);
    let mut active = if quirks.active.is_empty() { "-".to_string() } else { quirks.active.join(", ") };
    if let Some(like) = quirks.like {
        active.push_str(&format!(" ({})", lang.fmt("version-like", &[like])));
    }
    let pie = match pie {
        Seen::NotYet => lang.get("pie-not-yet"),
        Seen::Missing => lang.get("pie-missing"),
        Seen::Ready(version) => version.clone(),
        Seen::Other(protocol, version) => lang.fmt("pie-other", &[version, &protocol.to_string()]),
    };
    let rows = [
        (lang.get("version-platform"), format!("Pumpkin {pumpkin}")),
        (lang.get("version-workarounds"), active),
        ("PumpkinPIE".to_string(), pie),
    ];
    style::version(NAME, style::BRAND, env!("CARGO_PKG_VERSION"), rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_lists_the_active_workarounds() {
        let lang = crate::driver::lang("en");
        let text = reply(&lang, "0.2.1+26.3-26.51", &Seen::NotYet).plain();
        assert!(text.contains("Workarounds: own_tab_latency, resend_tab_names"), "{text}");
        let text = reply(&lang, "0.2.9+26.5-1", &Seen::NotYet).plain();
        assert!(text.contains("as on 0.2.2+26.3-26.60"), "{text}");
    }

    #[test]
    fn version_shows_the_state_of_pumpkinpie() {
        let lang = crate::driver::lang("en");
        let shown = |pie: Seen| reply(&lang, "0.2.2+26.3-26.60", &pie).plain();
        assert!(shown(Seen::Ready("0.2.5".into())).contains("PumpkinPIE: 0.2.5"));
        assert!(shown(Seen::Missing).contains("PumpkinPIE: not installed"));
        assert!(shown(Seen::Other(1, "0.3.0".into())).contains("PumpkinPIE: 0.3.0 speaks protocol 1"));
    }
}

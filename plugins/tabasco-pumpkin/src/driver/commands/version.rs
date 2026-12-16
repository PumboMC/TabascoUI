//! `/ui version`: the plugin version, the Pumpkin it runs on, the
//! workarounds that version needs and the state of PumpkinPIE.

use pumbo_common::lang::Lang;
use pumbo_common::rich::{Line, Segment, Text};
use pumbo_common::style;
use pumbo_common::text::Style;

use super::look;
use crate::driver::pie_link::Seen;
use crate::driver::quirks::Workarounds;

/// `pumpkin` is the version the server reports (`0.2.1+26.3-26.51`).
pub fn reply(lang: &Lang, pumpkin: &str, pie: &Seen) -> Text {
    let ui = look::ui();
    let quirks = Workarounds::new(pumpkin);
    let pie = match pie {
        Seen::NotYet => lang.get("pie-not-yet"),
        Seen::Missing => lang.get("pie-missing"),
        Seen::Ready(version) => version.clone(),
        Seen::Other(protocol, version) => lang.fmt("pie-other", &[version, &protocol.to_string()]),
    };
    let mut rows = vec![
        ui.field_value(&lang.get("version-platform"), &format!("Pumpkin {pumpkin}")),
        ui.field_value("PumpkinPIE", &pie),
        ui.section(&lang.get("version-workarounds"), Some(quirks.active.len())),
    ];
    for name in &quirks.active {
        rows.push(ui.item(4, ui.bullet(), Line::from(Segment::colored(*name, style::VALUE))));
    }
    if quirks.active.is_empty() {
        rows.push(ui.none(4, &lang.get("view-none")));
    }
    if let Some(like) = quirks.like {
        rows.push(Line::parse_with(&format!("    {}", lang.fmt("version-like", &[like])), Style::colored(style::INFO)));
    }
    let title = look::name().with(Segment::colored(format!(" {}", env!("CARGO_PKG_VERSION")), style::MUTED));
    ui.panel(title, rows, Line::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_lists_the_active_workarounds() {
        let lang = crate::driver::lang("en");
        let text = reply(&lang, "0.2.1+26.3-26.51", &Seen::NotYet).plain();
        assert!(text.contains("Workarounds (3)") && text.contains("• own_tab_latency"), "{text}");
        let text = reply(&lang, "0.3.9+26.5-1", &Seen::NotYet).plain();
        assert!(text.contains("as on 0.3.0+26.4-26.70"), "{text}");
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

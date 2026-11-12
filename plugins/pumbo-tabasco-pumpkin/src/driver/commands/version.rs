//! `/pt version`: the plugin version and the Pumpkin it runs on.

use pumbo_common::lang::Lang;
use pumbo_common::rich::Text;
use pumbo_common::style;

use crate::driver::NAME;

/// `pumpkin` is the version the server reports (`0.2.1+26.3-26.51`).
pub fn reply(lang: &Lang, pumpkin: &str) -> Text {
    let rows = [(lang.get("version-platform"), format!("Pumpkin {pumpkin}"))];
    style::version(NAME, style::BRAND, env!("CARGO_PKG_VERSION"), rows)
}

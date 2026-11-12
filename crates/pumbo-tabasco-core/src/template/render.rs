//! One render of a [`Template`]: markup for [`crate::api::Text::new`].

use pumbo_common::rich;
use pumbo_text::template::escape_mini;

use super::{Ask, Part, Template};

impl Template {
    /// The markup with every placeholder, slot and reference filled. A value
    /// goes in through `rich::mini`: its codes become tags that close
    /// themselves and every `<` stays text, so a value never brings a click, a
    /// hover or a font. A slot goes in literally. `ask` answers a value or a
    /// reference; a placeholder nobody answers is written back as it was
    /// written when `keep` is set. Nothing is scanned a second time.
    pub fn render(&self, slots: &[(&str, &str)], keep: bool, mut ask: impl FnMut(Ask) -> Option<String>) -> String {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                Part::Markup(markup) => out.push_str(markup),
                Part::Value(p) => match ask(Ask::Value(p)) {
                    Some(value) => out.push_str(&rich::mini(&value)),
                    None if keep => out.push_str(&escape_mini(&p.written())),
                    None => {}
                },
                Part::Slot(name) => match slots.iter().find(|(n, _)| n == name) {
                    Some((_, value)) => out.push_str(&escape_mini(value)),
                    None => out.push_str(&format!("{{{name}}}")),
                },
                Part::Animation(name) => out.push_str(&ask(Ask::Animation(name)).unwrap_or_default()),
                Part::Condition(name) => out.push_str(&ask(Ask::Condition(name)).unwrap_or_default()),
                // Images come with the resource pack.
                Part::Image(_) => {}
            }
        }
        out
    }
}

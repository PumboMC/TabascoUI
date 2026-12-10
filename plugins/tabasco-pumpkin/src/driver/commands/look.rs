//! How `/ui` shows itself in chat, with the chat look shared by the Pumbo
//! plugins (`pumbo_common::ui`): the `[UI]` tag in the red of TabascoUI, and
//! its name in the flame of the banner.

use pumbo_common::rich::{Line, Segment};
use pumbo_common::text::{Color, Style};
use pumbo_common::ui::{self, Ui};

/// The flame of the banner: yellow, orange, red.
const FLAME: [u32; 3] = [0xFFD23F, 0xFF7A1A, 0xFF3B30];

/// The name in the top bar of the help.
pub const NAME: &str = "TabascoUI";

/// `n` colours of the flame, one a step (a letter of the name, a square of a
/// meter): from yellow over orange to red.
pub fn flame(n: usize) -> Vec<Color> {
    let [yellow, orange, red] = FLAME;
    let last = n.saturating_sub(1).max(1) as f64;
    (0..n)
        .map(|i| {
            let t = i as f64 / last * 2.0;
            if t <= 1.0 { mix(yellow, orange, t) } else { mix(orange, red, t - 1.0) }
        })
        .collect()
}

/// The colour `f` of the way from `from` to `to`.
fn mix(from: u32, to: u32, f: f64) -> Color {
    let channel = |shift: u32| {
        let (a, b) = (f64::from((from >> shift) & 0xFF), f64::from((to >> shift) & 0xFF));
        ((a + (b - a) * f).round_ties_even() as u32) << shift
    };
    Color::Rgb(channel(16) | channel(8) | channel(0))
}

/// "TabascoUI" in bold, letter by letter in the flame.
pub fn name() -> Line {
    let mut line = Line::new();
    for (letter, color) in NAME.chars().zip(flame(NAME.chars().count())) {
        line.push(Segment::new(letter.to_string(), Style { color: Some(color), bold: true, ..Style::default() }));
    }
    line
}

/// The tag, the colours and the name of TabascoUI.
pub fn ui() -> Ui {
    Ui::new(ui::TABASCO).with_name(name())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_burns_from_yellow_to_red() {
        let name =
            "&#ffd23f&lT&#ffbc36&la&#ffa62c&lb&#ff9023&la&#ff7a1a&ls&#ff6a20&lc&#ff5a25&lo&#ff4b2a&lU&#ff3b30&lI";
        assert_eq!(super::name().legacy(), Line::parse(name).legacy());
        let meter: Vec<Color> = flame(12);
        assert_eq!(meter.first(), Some(&Color::Rgb(0xFFD23F)));
        assert_eq!(meter.get(1), Some(&Color::Rgb(0xFFC238)));
        assert_eq!(meter.get(4), Some(&Color::Rgb(0xFF9224)));
        assert_eq!(meter.last(), Some(&Color::Rgb(0xFF3B30)));
        assert_eq!(ui().tag().plain(), "[UI] ");
        assert_eq!(ui().tag_width(), 24);
    }
}

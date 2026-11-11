//! A text component of the host, built by replaying a plan of the driver.

use pumbo_tabasco_core::api::Text;
use pumbo_text::NamedColor;
use pumpkin_plugin_api::common::{NamedColor as ApiColor, RgbColor};
use pumpkin_plugin_api::text::TextComponent;

use crate::driver::component_plan::{Plan, Step, plan};

pub fn component(text: &Text) -> TextComponent {
    build(&plan(text))
}

fn build(plan: &Plan) -> TextComponent {
    let mut steps = plan.steps.iter().peekable();
    let mut c = match steps.next_if(|s| matches!(s, Step::Text(_))) {
        Some(Step::Text(text)) => TextComponent::text(text),
        _ => TextComponent::text(""),
    };
    for step in steps {
        c = match step {
            Step::Text(text) => c.add_child(TextComponent::text(text)),
            Step::Named(n) => c.color_named(named(*n)),
            Step::Rgb(r, g, b) => c.color_rgb(RgbColor { r: *r, g: *g, b: *b }),
            Step::Bold(on) => c.bold(*on),
            Step::Italic(on) => c.italic(*on),
            Step::Underlined(on) => c.underlined(*on),
            Step::Strikethrough(on) => c.strikethrough(*on),
            Step::Obfuscated(on) => c.obfuscated(*on),
            Step::Font(font) => c.font(font),
            Step::Insertion(text) => c.insertion(text),
            Step::OpenUrl(url) => c.click_open_url(url),
            Step::RunCommand(command) => c.click_run_command(command),
            Step::SuggestCommand(command) => c.click_suggest_command(command),
            Step::ChangePage(page) => c.click_change_page(*page),
            Step::CopyToClipboard(value) => c.click_copy_to_clipboard(value),
            Step::Hover(hover) => c.hover_show_text(build(hover)),
            Step::Child(child) => c.add_child(build(child)),
        };
    }
    c
}

pub(super) fn named(n: NamedColor) -> ApiColor {
    match n {
        NamedColor::Black => ApiColor::Black,
        NamedColor::DarkBlue => ApiColor::DarkBlue,
        NamedColor::DarkGreen => ApiColor::DarkGreen,
        NamedColor::DarkAqua => ApiColor::DarkAqua,
        NamedColor::DarkRed => ApiColor::DarkRed,
        NamedColor::DarkPurple => ApiColor::DarkPurple,
        NamedColor::Gold => ApiColor::Gold,
        NamedColor::Gray => ApiColor::Gray,
        NamedColor::DarkGray => ApiColor::DarkGray,
        NamedColor::Blue => ApiColor::Blue,
        NamedColor::Green => ApiColor::Green,
        NamedColor::Aqua => ApiColor::Aqua,
        NamedColor::Red => ApiColor::Red,
        NamedColor::LightPurple => ApiColor::LightPurple,
        NamedColor::Yellow => ApiColor::Yellow,
        NamedColor::White => ApiColor::White,
    }
}

//! A text as the steps of the component builder of the host. The host takes
//! text components only through its builder (`from-json` drops fields it does
//! not know without a word, T4), so the binding replays these steps and
//! decides nothing itself.

use pumbo_tabasco_core::api::Text;
use pumbo_text::{ClickEvent, Color, Component, Content, HoverEvent, NamedColor};

/// One component: its text, then its style, then its children.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Always the first step.
    Text(String),
    Named(NamedColor),
    Rgb(u8, u8, u8),
    Bold(bool),
    Italic(bool),
    Underlined(bool),
    Strikethrough(bool),
    Obfuscated(bool),
    Font(String),
    Insertion(String),
    OpenUrl(String),
    RunCommand(String),
    SuggestCommand(String),
    ChangePage(u32),
    CopyToClipboard(String),
    Hover(Plan),
    Child(Plan),
}

pub fn plan(text: &Text) -> Plan {
    of(text.component())
}

fn of(c: &Component) -> Plan {
    let text = match &c.content {
        Content::Text(t) => t.clone(),
        // `Text` holds text content only (`api::Text` checks it).
        _ => String::new(),
    };
    let mut steps = vec![Step::Text(text)];
    let s = &c.style;
    match s.color {
        Some(Color::Named(n)) => steps.push(Step::Named(n)),
        Some(Color::Rgb(rgb)) => {
            let [_, r, g, b] = rgb.to_be_bytes();
            steps.push(Step::Rgb(r, g, b));
        }
        None => {}
    }
    for (value, step) in [
        (s.bold, Step::Bold as fn(bool) -> Step),
        (s.italic, Step::Italic),
        (s.underlined, Step::Underlined),
        (s.strikethrough, Step::Strikethrough),
        (s.obfuscated, Step::Obfuscated),
    ] {
        steps.extend(value.map(step));
    }
    steps.extend(s.font.clone().map(Step::Font));
    steps.extend(s.insertion.clone().map(Step::Insertion));
    match &s.click_event {
        Some(ClickEvent::OpenUrl(url)) => steps.push(Step::OpenUrl(url.clone())),
        Some(ClickEvent::RunCommand(command)) => steps.push(Step::RunCommand(command.clone())),
        Some(ClickEvent::SuggestCommand(command)) => steps.push(Step::SuggestCommand(command.clone())),
        Some(ClickEvent::ChangePage(page)) => steps.extend(u32::try_from(*page).ok().map(Step::ChangePage)),
        Some(ClickEvent::CopyToClipboard(value)) => steps.push(Step::CopyToClipboard(value.clone())),
        _ => {}
    }
    if let Some(HoverEvent::ShowText(hover)) = &s.hover_event {
        steps.push(Step::Hover(of(hover)));
    }
    steps.extend(c.extra.iter().map(|child| Step::Child(of(child))));
    Plan { steps }
}

#[cfg(test)]
mod tests {
    use pumbo_tabasco_core::api::Text;
    use pumbo_text::NamedColor;

    use super::*;

    fn plan_of(markup: &str) -> Plan {
        plan(&Text::new(markup).expect("a text"))
    }

    /// Every step of a plan and of the plans inside it, in order.
    fn all(plan: &Plan) -> Vec<Step> {
        plan.steps
            .iter()
            .flat_map(|s| {
                let mut out = vec![s.clone()];
                if let Step::Hover(p) | Step::Child(p) = s {
                    out.extend(all(p));
                }
                out
            })
            .collect()
    }

    #[test]
    fn plan_carries_color_font_click_and_hover() {
        let p = plan_of("<red><font:minecraft:uniform><click:run_command:'/spawn'><hover:show_text:'<b>Go'>Spawn");
        let steps = all(&p);
        for wanted in [
            Step::Text("Spawn".into()),
            Step::Named(NamedColor::Red),
            Step::Font("minecraft:uniform".into()),
            Step::RunCommand("/spawn".into()),
            Step::Bold(true),
            Step::Text("Go".into()),
        ] {
            assert!(steps.contains(&wanted), "{wanted:?} in {steps:?}");
        }
        assert!(steps.iter().any(|s| matches!(s, Step::Hover(_))));
        let p =
            plan_of("<#ff8800><click:open_url:https://example.com>x<click:change_page:3>y<click:suggest_command:/a>z");
        let steps = all(&p);
        for wanted in [
            Step::Rgb(0xff, 0x88, 0x00),
            Step::OpenUrl("https://example.com".into()),
            Step::ChangePage(3),
            Step::SuggestCommand("/a".into()),
        ] {
            assert!(steps.contains(&wanted), "{wanted:?} in {steps:?}");
        }
    }

    #[test]
    fn plan_nests_hover_texts() {
        let p = plan_of("<hover:show_text:'<hover:show_text:\\'deep\\'>mid'>top");
        let Some(Step::Hover(mid)) = p.steps.iter().find(|s| matches!(s, Step::Hover(_))) else {
            panic!("no hover in {p:?}");
        };
        let Some(Step::Hover(deep)) = mid.steps.iter().find(|s| matches!(s, Step::Hover(_))) else {
            panic!("no hover in {mid:?}");
        };
        assert_eq!(deep.steps, vec![Step::Text("deep".into())]);
    }

    #[test]
    fn plan_of_plain_text_is_one_step() {
        assert_eq!(plan_of("hello").steps, vec![Step::Text("hello".into())]);
        assert_eq!(plan_of("").steps, vec![Step::Text(String::new())]);
    }
}

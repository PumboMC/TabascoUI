//! A chat format in parts. The parts make one line that goes the way of a
//! `format`: each part is its text with its hover, its click and the text of
//! a shift-click around it. A part starts without the codes of the part
//! before it, and the tags it opens end with it.

use super::FILE;
use super::config::{Format, Part};
use super::format::shows_message;
use crate::api::config::Problem;

/// The parts as one line of a format.
pub fn line(parts: &[Part]) -> String {
    parts.iter().map(markup).collect::<Vec<_>>().join("<reset>")
}

/// One part: its tags of hover, click and insert around `&r` and its text, so
/// the codes of the part before it stop there; the codes of the whole line
/// become tags in one pass.
fn markup(part: &Part) -> String {
    let hover = hover(part);
    let (action, value) = clicks(part).next().unwrap_or_default();
    let events =
        [("hover:show_text", "hover", hover.as_str()), (action, "click", value), ("insert", "insert", &part.insert)];
    let events: Vec<_> = events.into_iter().filter(|(_, _, value)| !value.is_empty()).collect();
    let open: String = events
        .iter()
        .map(|(tag, _, value)| format!("<{tag}:'{}'>", value.replace('\\', "\\\\").replace('\'', "\\'")))
        .collect();
    let close: String = events.iter().rev().map(|(_, name, _)| format!("</{name}>")).collect();
    format!("{open}&r{}{close}", part.text)
}

/// The lines of the hover of a part as one text; empty without one.
fn hover(part: &Part) -> String {
    let lines = part.hover.list();
    if lines.iter().all(|line| line.is_empty()) { String::new() } else { lines.join("&r<br>") }
}

/// The clicks of a part, each as the action of its tag and its value.
fn clicks(part: &Part) -> impl Iterator<Item = (&'static str, &str)> {
    let actions = [
        ("click:suggest_command", part.suggest.as_str()),
        ("click:run_command", part.run.as_str()),
        ("click:copy_to_clipboard", part.copy.as_str()),
        ("click:open_url", part.url.as_str()),
    ];
    actions.into_iter().filter(|(_, value)| !value.is_empty())
}

/// What is wrong with the parts of format `index`, each with its key.
pub fn problems(index: usize, format: &Format) -> Vec<Problem> {
    let error = |key: String, message: &str| Problem {
        file: FILE.into(),
        key,
        message: message.into(),
        line: None,
        warning: false,
    };
    let mut out = Vec::new();
    if !format.parts.is_empty() && !format.format.is_empty() {
        out.push(error(format!("formats[{index}]"), "a format takes format or parts, not both"));
    }
    for (j, part) in format.parts.iter().enumerate() {
        let key = format!("formats[{index}].parts[{j}]");
        if part.text.is_empty() {
            out.push(error(format!("{key}.text"), "a part needs a text"));
        }
        if clicks(part).count() > 1 {
            out.push(error(key.clone(), "a part takes one of suggest, run, copy and url"));
        }
        let fields = [&*part.suggest, &*part.run, &*part.copy, &*part.url, &*part.insert];
        let events = !hover(part).is_empty() || fields.iter().any(|field| !field.is_empty());
        if part.hover.list().into_iter().chain(fields).any(shows_message) {
            out.push(error(key, "{message} stands only in the text of a part"));
        } else if events && shows_message(&part.text) {
            out.push(error(key, "a part with {message} takes no hover, click or insert"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use pumbo_text::{ClickEvent, Color, Component, HoverEvent, NamedColor};

    use super::super::tests::{answer, core, join, part, say};
    use crate::api::Text;

    /// The one line of `message` from Alfa with `chat.toml`; his rank is
    /// Owner of weight 100, with the prefix `[O] `.
    fn line(chat: &str, message: &str) -> Text {
        let mut core = core(chat, "");
        let alfa = join(&mut core, "Alfa");
        answer(&mut core, 0, |_, p| match p.name.as_str() {
            "pumboperms_prefix" => Some("[O] ".into()),
            "pumboperms_rank" => Some("Owner".into()),
            "pumboperms_weight" => Some("100".into()),
            _ => None,
        });
        let lines = say(&mut core, alfa, message);
        let [(_, text)] = lines.as_slice() else { panic!("one line: {lines:?}") };
        text.clone()
    }

    /// The text of a hover with the color of each run.
    fn hover_of(c: &Component) -> Vec<(String, Option<Color>)> {
        let Some(HoverEvent::ShowText(hover)) = &c.style.hover_event else { return Vec::new() };
        let mut out = vec![(hover.plain_text(), hover.style.color)];
        out.extend(hover.extra.iter().map(|run| (run.plain_text(), run.style.color)));
        out.retain(|(text, _)| !text.is_empty());
        out
    }

    #[test]
    fn parts_make_one_line_with_hovers_and_clicks() {
        let chat = "[[formats]]\nparts = [\n\
            { text = \"{prefix}\", hover = [\"&f%pumboperms_rank%\", \"&7Weight &f%pumboperms_weight%\"], copy = \"{name}\" },\n\
            { text = \"&f{name}\", hover = \"&7Click to write to {name}\", suggest = \"/msg {name} \", insert = \"{name}\" },\n\
            { text = \" &8» &7{message}\" },\n]\n";
        let text = line(chat, "hi");
        assert_eq!(text.plain(), "[O] Alfa » hi");
        let (white, gray) = (Some(Color::Named(NamedColor::White)), Some(Color::Named(NamedColor::Gray)));
        let rank = part(text.component(), "[O]").expect("the prefix");
        let lines = hover_of(rank);
        assert_eq!(lines.first().map(|(t, _)| t.as_str()), Some("Owner\nWeight 100"));
        assert_eq!(
            lines.get(1..),
            Some(&[("Owner".into(), white), ("\n".into(), None), ("Weight ".into(), gray), ("100".into(), white)][..])
        );
        assert_eq!(rank.style.click_event, Some(ClickEvent::CopyToClipboard("Alfa".into())));
        let name = part(text.component(), "Alfa").expect("the nick");
        assert_eq!(hover_of(name).first().map(|(t, _)| t.as_str()), Some("Click to write to Alfa"));
        assert_eq!(name.style.click_event, Some(ClickEvent::SuggestCommand("/msg Alfa ".into())));
        assert_eq!(name.style.insertion.as_deref(), Some("Alfa"));
        for rest in ["»", "hi"] {
            let rest = part(text.component(), rest).expect("the rest");
            let style = &rest.style;
            assert_eq!((&style.hover_event, &style.click_event, &style.insertion), (&None, &None, &None), "{rest:?}");
        }
    }

    #[test]
    fn color_of_a_part_stays_in_it() {
        let chat = "[[formats]]\nparts = [{ text = \"&c{name}\" }, { text = \":\" }, { text = \"<blue> \" }, { text = \"{message}\" }]\n";
        let shown = crate::text::gradient::tests::colors(&line(chat, "hi"));
        let red = Some(0xFF5555);
        let wanted = [('A', red, false), ('l', red, false), ('f', red, false), ('a', red, false), (':', None, false)];
        assert_eq!(shown.get(..5), Some(&wanted[..]));
        assert_eq!(shown.get(5..), Some(&[(' ', Some(0x5555FF), false), ('h', None, false), ('i', None, false)][..]));
    }

    /// What a reload with `chat.toml` reports, as `key: message`; a warning says so.
    fn problems(chat: &str) -> Vec<String> {
        use crate::api::Caps;
        use crate::api::config::Candidate;
        let mut core = crate::engine::Core::new(Caps::pumpkin(), vec![Box::new(super::super::Chat::default())]);
        let files = [("chat.toml", chat), ("config.toml", "[features]\nchat = true\n")];
        let problems = match core.commit(Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())))) {
            Ok(summary) => summary.warnings,
            Err(problems) => problems,
        };
        let warning = |warning: bool| if warning { "warning " } else { "" };
        problems.into_iter().map(|p| format!("{}{}: {}", warning(p.warning), p.key, p.message)).collect()
    }

    #[test]
    fn part_with_the_message_takes_no_hover_or_click() {
        let chat = "[[formats]]\nparts = [{ text = \"{name}: {message}\", insert = \"{name}\" }]\n";
        assert_eq!(problems(chat), ["formats[0].parts[0]: a part with {message} takes no hover, click or insert"]);
        // The message stands in the text of a part and nowhere else.
        let chat = "[[formats]]\nparts = [{ text = \"{name}\", hover = [\"a\", \"{message}\"] }, { text = \": {message}\" }]\n";
        assert_eq!(problems(chat), ["formats[0].parts[0]: {message} stands only in the text of a part"]);
        // A format in parts without it gets the warning at its parts.
        assert_eq!(
            problems("[[formats]]\nparts = [{ text = \"{name}\" }]\n"),
            ["warning formats[0].parts: a format without {message} shows no message"]
        );
    }

    #[test]
    fn part_takes_one_click() {
        let chat = "[[formats]]\nparts = [{ text = \"{name}\", run = \"/spawn\", url = \"https://example.com\" }, { text = \"{message}\" }]\n";
        assert_eq!(problems(chat), ["formats[0].parts[0]: a part takes one of suggest, run, copy and url"]);
        let chat = "[[formats]]\nparts = [{ hover = \"x\" }, { text = \"{message}\" }]\n";
        assert_eq!(problems(chat), ["formats[0].parts[0].text: a part needs a text"]);
    }

    #[test]
    fn format_and_parts_exclude_each_other() {
        let chat = "[[formats]]\nformat = \"{name}: {message}\"\nparts = [{ text = \"{message}\" }]\n";
        assert_eq!(problems(chat), ["formats[0]: a format takes format or parts, not both"]);
    }
}

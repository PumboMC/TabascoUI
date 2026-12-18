//! Templates: text of an admin with placeholders (`%namespace_key%`,
//! `%namespace_key:arg%`, `%namespace_key|fallback%`), slots (`{name}`),
//! styles from values (`<style:%namespace_key%>…</style>`) and references to
//! animations (`%animation:name%`), conditions (`%condition:name%`) and
//! images (`<img:name>`). A template is compiled once ([`compile`]) and
//! rendered in one pass whenever a value changes ([`Template::render`]).

mod compile;
mod fallback;
pub mod parse_command;
mod render;
pub mod soft;

pub use compile::{Compiled, compile, compile_with};
pub use pumbo_text::template::Placeholder;
pub use render::Fill;

/// A compiled template; the default one is empty.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Template {
    parts: Vec<Part>,
    /// The gradients of its text that move by themselves, as written, each
    /// with its step in milliseconds.
    motions: Vec<(String, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    /// Text of the admin, codes already turned into tags.
    Markup(String),
    /// A value from outside: untrusted. With the parts of its fallback, shown
    /// instead of an empty value or one nobody answers.
    Value(Placeholder, Option<Vec<Part>>),
    /// `<style:%placeholder%>`: the colors and decorations of a value, open
    /// until [`Part::StyleEnd`]; with the codes of its fallback.
    Style(Placeholder, Option<String>),
    /// `</style>`.
    StyleEnd,
    /// Filled by the module; shown literally.
    Slot(String),
    /// A short slot such as `{prefix}` or `{ping}`: a value of the player that is empty without an answer.
    Soft(Placeholder),
    Animation(String),
    Condition(String),
    /// `<img:name>` and its markup: the glyph, or nothing while images are off.
    Image {
        name: String,
        glyph: String,
    },
    /// What a render fills in from here on stands in the argument of a tag
    /// quoted with this character, or outside quotes.
    Quote(Option<char>),
}

/// What a render asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask<'a> {
    Value(&'a Placeholder),
    /// The current frame of an animation, as markup.
    Animation(&'a str),
    /// The text a condition gives now, as markup.
    Condition(&'a str),
    /// The markup of an image a rank text shows.
    Image(&'a str),
}

/// What a template refers to in other files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reference<'a> {
    Animation(&'a str),
    Condition(&'a str),
    Image(&'a str),
}

impl Template {
    /// Every part, those of fallbacks too (a fallback holds no fallback).
    fn every(&self) -> impl Iterator<Item = &Part> {
        self.parts.iter().flat_map(|part| {
            let fallback = match part {
                Part::Value(_, Some(fallback)) => fallback.as_slice(),
                _ => &[],
            };
            std::iter::once(part).chain(fallback)
        })
    }

    pub fn references(&self) -> impl Iterator<Item = Reference<'_>> {
        self.every().filter_map(|p| match p {
            Part::Animation(name) => Some(Reference::Animation(name)),
            Part::Condition(name) => Some(Reference::Condition(name)),
            Part::Image { name, .. } => Some(Reference::Image(name)),
            _ => None,
        })
    }

    /// The placeholders whose values the template shows.
    pub fn placeholders(&self) -> impl Iterator<Item = &Placeholder> {
        self.every().filter_map(|p| match p {
            Part::Value(placeholder, _) | Part::Style(placeholder, _) => Some(placeholder),
            _ => None,
        })
    }

    /// The gradients of its text that move by themselves, as written, each
    /// with its step in milliseconds.
    pub fn motions(&self) -> impl Iterator<Item = &(String, u64)> {
        self.motions.iter()
    }

    /// The slots it fills, `name` for `{name}`.
    pub fn slots(&self) -> impl Iterator<Item = &str> {
        self.every().filter_map(|p| match p {
            Part::Slot(name) => Some(name.as_str()),
            _ => None,
        })
    }

    /// The placeholders behind its short slots, `{prefix}`, `{ping}` and the others.
    pub fn soft(&self) -> impl Iterator<Item = &Placeholder> {
        self.every().filter_map(|p| match p {
            Part::Soft(placeholder) => Some(placeholder),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use pumbo_text::{Color, HoverEvent, NamedColor};

    use super::*;
    use crate::api::Text;

    fn render(source: &str, slots: &[(&str, &str)], value: Option<&str>) -> Text {
        let compiled = compile(source).expect("compiles");
        let markup = compiled.template.render(slots, true, |ask| match ask {
            Ask::Value(_) => value.map(String::from),
            _ => None,
        });
        Text::new(&markup).expect("a text")
    }

    fn no_events(c: &pumbo_text::Component) -> bool {
        c.style.click_event.is_none()
            && c.style.font.is_none()
            && !matches!(c.style.hover_event, Some(HoverEvent::ShowText(_)))
            && c.extra.iter().all(no_events)
    }

    #[test]
    fn value_cannot_bring_a_click() {
        let value = "<click:run_command:/op me><hover:show_text:'x'><font:uniform>Steve";
        let t = render("Hi %player_name%!", &[], Some(value));
        assert!(no_events(t.component()), "{:?}", t.component());
        assert_eq!(t.plain(), format!("Hi {value}!"));
    }

    #[test]
    fn value_colors_do_not_leak() {
        let t = render("%pumboperms_prefix% after", &[], Some("&c[Admin]"));
        let parts = &t.component().extra;
        let after = parts.iter().find(|c| c.plain_text() == " after").expect("the text after the value");
        assert_eq!(after.style.color, None);
        let prefix = parts.iter().find(|c| c.plain_text() == "[Admin]").expect("the value");
        // A rank text writes `&c` as the tag `<red>`.
        assert_eq!(prefix.style.color, Some(Color::Named(NamedColor::Red)));
        // A code of the admin before the placeholder colours the value.
        let t = render("&6%server_online%", &[], Some("7"));
        assert_eq!(t.component().style.color, Some(Color::Named(NamedColor::Gold)));
    }

    #[test]
    fn value_cannot_bring_a_legacy_code() {
        // A vanilla client reads `§` codes inside the text of a component.
        let t = render("A %x_y% B {name}", &[("name", "Bob")], Some("§kX§c&6Y"));
        assert_eq!(t.plain(), "A kXcY B Bob");
        let gold = t.component().extra.iter().find(|c| c.plain_text() == "Y").map(|c| c.style.color);
        assert_eq!(gold, Some(Some(Color::Rgb(0xFFAA00))), "the `&` code still colors: {:?}", t.component());
    }

    #[test]
    fn slot_text_is_shown_literally() {
        let t = render("{name}: hi", &[("name", "<red>Bob&c\\")], None);
        assert_eq!(t.plain(), "<red>Bob&c\\: hi");
        assert!(no_events(t.component()));
        assert_eq!(t.component().style.color, None);
    }

    #[test]
    fn context_is_refused_on_pumpkin() {
        for source in ["%rank@survival%", "%server_online@global%", "%meta_rank:x@group=survivals%"] {
            assert!(compile(source).is_err(), "{source}");
        }
        assert!(compile("%server_online%").is_ok());
    }

    #[test]
    fn unresolved_placeholder_renders_as_written() {
        let template = compile("a %x_y:1% b <red>%z_w%").expect("compiles").template;
        assert_eq!(Text::new(&template.render(&[], true, |_| None)).expect("a text").plain(), "a %x_y:1% b %z_w%");
        assert_eq!(Text::new(&template.render(&[], false, |_| None)).expect("a text").plain(), "a  b ");
        assert_eq!(template.placeholders().map(Placeholder::written).collect::<Vec<_>>(), ["%x_y:1%", "%z_w%"]);
    }

    #[test]
    fn short_forms_stand_for_their_placeholders() {
        let pairs = [
            ("{online}", "%tabasco_online%"),
            ("{ping}", "%tabasco_ping%"),
            ("{world}", "%tabasco_world%"),
            ("{rank}", "%pumboperms_rank%"),
            ("{group}", "%pumboperms_group%"),
            ("{prefix}", "%pumboperms_prefix%"),
            ("{suffix}", "%pumboperms_suffix%"),
        ];
        for (short, long) in pairs {
            let template = compile(short).expect("compiles").template;
            assert_eq!(template.soft().map(Placeholder::written).collect::<Vec<_>>(), [long]);
            assert_eq!(render(&format!("a {short} b"), &[], Some("7")).plain(), "a 7 b", "{short}");
            assert_eq!(render(&format!("a {short} b"), &[], None).plain(), "a  b", "{short} without an answer");
        }
        assert_eq!(render("{nope}", &[], Some("7")).plain(), "{nope}", "other slots stay slots");
    }

    #[test]
    fn argument_outside_the_pumpkinpie_set_warns() {
        let compiled = compile("%pumboperms_meta:a!b% %server_online:lobby-1/x.y:z_%").expect("compiles");
        assert_eq!(compiled.warnings.len(), 1, "{:?}", compiled.warnings);
        assert!(compiled.warnings.iter().all(|w| w.contains("%pumboperms_meta:a!b%")));
        assert!(compile("%pumboperms_meta:color%").expect("compiles").warnings.is_empty());
    }

    #[test]
    fn fallback_shows_without_a_value() {
        let template = compile("&6%x_y|&cnone {name}% after").expect("compiles").template;
        let shown = |fill: &Fill, keep: bool| {
            let markup = template.fill(&[("name", "Bob")], keep, |_| fill.clone()).expect("nothing waits");
            Text::new(&markup).expect("a text")
        };
        assert_eq!(shown(&Fill::Value("7".into()), true).plain(), "7 after");
        // An empty value and one nobody answers give way to the fallback, with `keep` too.
        for fill in [Fill::Value(String::new()), Fill::Unresolved] {
            for keep in [true, false] {
                let t = shown(&fill, keep);
                assert_eq!(t.plain(), "none Bob after", "{fill:?} {keep}");
                let color =
                    |text: &str| t.component().extra.iter().find(|c| c.plain_text() == text).map(|c| c.style.color);
                assert_eq!(color("none Bob"), Some(Some(Color::Named(NamedColor::Red))), "{:?}", t.component());
                assert_eq!(color(" after"), Some(Some(Color::Named(NamedColor::Gold))), "{:?}", t.component());
            }
        }
        assert_eq!(template.fill(&[], true, |_| Fill::Pending), None);
        // An empty fallback shows nothing.
        assert_eq!(compile("[%x_y|%]").expect("compiles").template.render(&[], true, |_| None), "[]");
    }

    #[test]
    fn fallback_belongs_to_its_placeholder() {
        let template = compile("%a_b% %a_b|x% 50%% %c_d:1|y:z% %e_f%").expect("compiles").template;
        assert_eq!(template.render(&[], true, |_| None), "%a_b% x 50% y:z %e_f%");
        let asked: Vec<String> = template.placeholders().map(Placeholder::written).collect();
        assert_eq!(asked, ["%a_b%", "%a_b%", "%c_d:1%", "%e_f%"]);
        // Only a placeholder has one, and a code inside a placeholder may not move the count.
        assert!(compile("%animation:wave|x%").is_err());
        assert!(compile("%x&r_y% %a_b|z%").is_err());
        assert!(compile("%x&r_y% %a_b%").is_ok(), "no fallback, nothing to move");
    }

    /// Each character of the text of `source` with `value` in its placeholder:
    /// its color, and whether it is bold.
    fn styled(source: &str, value: Option<&str>) -> Vec<(char, Option<u32>, bool)> {
        crate::text::gradient::tests::colors(&render(source, &[("name", "Alfa")], value))
    }

    #[test]
    fn style_of_a_value_reaches_the_name() {
        let source = "<style:%pumboperms_meta:namecolor|&7%>{name}</style>!";
        let bold_blue = [('A', Some(0x3FD0FF), true), ('l', Some(0x3FD0FF), true)];
        assert_eq!(styled(source, Some("&#3FD0FF&l")).get(..2), Some(&bold_blue[..]));
        assert_eq!(styled(source, Some("&#3FD0FF&l")).last(), Some(&('!', None, false)), "</style> ends it");
        // The codes of the fallback count the same way; without one, nothing opens.
        assert_eq!(styled(source, Some("")).first(), Some(&('A', Some(0xAAAAAA), false)));
        assert_eq!(styled(source, None).first(), Some(&('A', Some(0xAAAAAA), false)));
        assert_eq!(styled("<style:%x_y%>{name}</style>", Some("")).first(), Some(&('A', None, false)));
        // `\<` stays text, and a placeholder nobody answers shows as written, before the text.
        assert_eq!(render("\\<style:%x_y%>{name}", &[("name", "Alfa")], Some("v")).plain(), "<style:v>Alfa");
        assert_eq!(render("<style:%x_y%>{name}</style>", &[("name", "Alfa")], None).plain(), "%x_y%Alfa");
    }

    #[test]
    fn style_value_brings_no_click_or_font() {
        let value = "<click:run_command:/op me><hover:show_text:'x'><font:uniform>&c";
        let t = render("<style:%x_y%>{name}</style>", &[("name", "Alfa")], Some(value));
        assert_eq!(t.plain(), "Alfa", "the text of the value does not show");
        assert!(no_events(t.component()), "{:?}", t.component());
        assert_eq!(styled("<style:%x_y%>{name}</style>", Some(value)).first(), Some(&('A', Some(0xFF5555), false)));
    }

    #[test]
    fn style_takes_colors_and_a_gradient_from_a_rank_text() {
        let source = "<style:%pumboperms_meta:namecolor%>{name}</style>!";
        let shown = styled(source, Some("<gradient:#FF5740:#FFB540>"));
        assert_eq!(shown.first(), Some(&('A', Some(0xFF5740), false)));
        assert_eq!(shown.get(3), Some(&('a', Some(0xFFB540), false)));
        assert_eq!(shown.last(), Some(&('!', None, false)), "</style> ends it");
        // Tags count like codes, the last color first.
        assert_eq!(styled(source, Some("<blue><red><bold>")).first(), Some(&('A', Some(0xFF5555), true)));
        // A gradient that flows moves the nick with the clock.
        let markup = compile(source).expect("compiles").template.render(&[("name", "Alfa")], true, |ask| match ask {
            Ask::Value(_) => Some("<gradient:#FF5740:#FFB540:flow=2s>".into()),
            _ => None,
        });
        let at = |now_ms| {
            let (settled, _) = crate::text::motion::settle(&markup, now_ms, crate::api::PLAY);
            crate::text::gradient::tests::colors(&Text::new(&settled).expect("a text"))
        };
        assert_ne!(at(0), at(1_000));
        // A value of another source brings no tag.
        assert_eq!(styled("<style:%x_y%>{name}</style>", Some("<red>")).first(), Some(&('A', None, false)));
    }

    #[test]
    fn rank_text_brings_its_tags_into_the_template() {
        let shown = styled("{prefix}{name} %pumboperms_suffix%", Some("<red>[A]"));
        assert_eq!(shown.first(), Some(&('[', Some(0xFF5555), false)));
        assert_eq!(shown.get(3), Some(&('A', None, false)), "the nick after the prefix");
        assert_eq!(shown.last(), Some(&(']', Some(0xFF5555), false)));
        // A gradient of the rank inside one of the admin: both keep their colors.
        let prefix = "<gradient:#00ff00:#00ffff>VIP</gradient> ";
        let t = render("<gradient:#ff0000:#0000ff>{prefix}{name}</gradient>!", &[("name", "Alfa")], Some(prefix));
        assert_eq!(t.plain(), "VIP Alfa!");
        let shown = crate::text::gradient::tests::colors(&t);
        assert_eq!(shown.first(), Some(&('V', Some(0x00FF00), false)));
        assert_eq!(shown.get(2), Some(&('P', Some(0x00FFFF), false)));
        assert_eq!(shown.get(3), Some(&(' ', Some(0xFF0000), false)));
        assert_eq!(shown.last(), Some(&('!', None, false)));
    }

    #[test]
    fn value_of_another_source_stays_text() {
        let t = render("%player_name% {name}", &[("name", "<img:owner>")], Some("<img:owner><red>x"));
        assert_eq!(t.plain(), "<img:owner><red>x <img:owner>");
        assert!(crate::text::gradient::tests::colors(&t).iter().all(|(_, rgb, _)| rgb.is_none()), "{t:?}");
    }

    #[test]
    fn value_inside_a_quoted_argument_keeps_the_tag_whole() {
        // A value, a rank text and a slot in quotes, each with a quote and a backslash of its own.
        let source = "<hover:show_text:'%pumboperms_rank% %player_name% {prefix}{name}'>x</hover> after \
                      <click:suggest_command:\"/msg %x_y%\">y";
        let markup = compile(source).expect("compiles").template.render(&[("name", "N'\\k")], true, |ask| match ask {
            Ask::Value(p) if p.name == "pumboperms_rank" => Some("O'Neil".into()),
            Ask::Value(p) if p.name == "player_name" => Some("it's \"\\o/\"".into()),
            Ask::Value(p) if p.name == "x_y" => Some("a \"b\" 'c'".into()),
            Ask::Value(_) => Some("[A'] ".into()),
            _ => None,
        });
        let t = Text::new(&markup).expect("a text");
        assert_eq!(t.plain(), "x after y", "{markup}");
        let x = t.component().extra.iter().find(|c| c.plain_text() == "x").expect("x");
        let Some(HoverEvent::ShowText(hover)) = &x.style.hover_event else { panic!("no hover: {t:?}") };
        assert_eq!(hover.plain_text(), "O'Neil it's \"\\o/\" [A'] N'\\k");
        let y = t.component().extra.iter().find(|c| c.plain_text() == "y").expect("y");
        let click = Some(pumbo_text::ClickEvent::SuggestCommand("/msg a \"b\" 'c'".into()));
        assert_eq!(y.style.click_event, click);
    }

    #[test]
    fn value_after_a_lone_bracket_and_an_apostrophe_stays_text() {
        // A `<` that opens no tag starts no quoted argument: the value keeps its one backslash.
        let value = "<click:run_command:/op me>O'Neil";
        for source in ["<3 Steve's home: %x_y%", "< Today's word: %x_y% >", "<- Don't forget {name}: %x_y%"] {
            let t = render(source, &[("name", "<b>N'k")], Some(value));
            assert!(no_events(t.component()), "{source}: {t:?}");
            assert!(crate::text::gradient::tests::colors(&t).iter().all(|(_, _, bold)| !bold), "{source}: {t:?}");
        }
        let t = render("<3 Steve's home: %x_y%", &[], Some(value));
        assert_eq!(t.plain(), format!("<3 Steve's home: {value}"));
    }

    #[test]
    fn style_and_gradient_go_together() {
        let shown = styled("<gradient:#ff0000:#0000ff><style:%x_y%>ab</style></gradient>c", Some("&c&l"));
        assert_eq!(shown, [('a', Some(0xFF0000), true), ('b', Some(0x0000FF), true), ('c', None, false)]);
    }

    #[test]
    fn references_are_kept_apart() {
        let compiled = compile("%animation:welcome% %condition:slow% <img:coin> %x_y%").expect("compiles");
        let markup = compiled.template.render(&[], true, |ask| match ask {
            Ask::Animation(name) => Some(format!("<gold>{name}")),
            Ask::Condition(name) => Some(name.to_uppercase()),
            Ask::Value(_) | Ask::Image(_) => None,
        });
        assert_eq!(markup, "<gold>welcome SLOW  %x_y%");
    }
}

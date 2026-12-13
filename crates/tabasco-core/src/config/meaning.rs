//! What the texts of a candidate mean, apart from their format: every template
//! compiles, its tags keep to the rules of the client, and what it refers to
//! exists; a text that reaches many players with each change does not change
//! often.

use std::collections::{BTreeMap, BTreeSet};

use super::read::Problem;
use super::types::Settings;
use crate::derived::{Derived, Needs};
use crate::template::{Placeholder, Reference, Template, compile_with};
use crate::text::{codes, sanitize};
use crate::values;

/// A text that reaches many players with each change changes at most this
/// often without a warning.
pub const CALM_MS: u64 = 5_000;

/// An animation in a text that each player gets on his own shows a new frame
/// at most this often without a warning: the server builds the text for
/// every player, so with many players frames drop.
pub const FRAME_MS: u64 = 250;

/// The namespace of the own placeholders and of the permissions under the
/// earlier name of the plugin; a config that still uses it gets a warning.
const OLD_NAMESPACE: &str = "pumbotabasco";

/// What templates may refer to: the tables of `animations.toml` and
/// `conditions.toml`, and the images.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    pub animations: BTreeSet<String>,
    pub conditions: BTreeSet<String>,
    pub images: BTreeSet<String>,
    /// The character of every image while the pack has an address; none without one.
    pub glyphs: BTreeMap<String, char>,
}

/// Compiles the template at `key` of `file`; what is wrong goes to `problems`.
pub fn template(file: &str, key: &str, source: &str, names: &Names, problems: &mut Vec<Problem>) -> Option<Template> {
    let problem =
        |message: String, warning: bool| Problem { file: file.into(), key: key.into(), message, line: None, warning };
    let compiled = match compile_with(source, &names.glyphs) {
        Ok(compiled) => compiled,
        Err(why) => {
            problems.push(problem(why, false));
            return None;
        }
    };
    problems.extend(compiled.warnings.into_iter().map(|warning| problem(warning, true)));
    let (_, rejected) = sanitize(&codes::to_tags(source).0);
    problems.extend(
        rejected
            .into_iter()
            .map(|tag| problem(format!("{tag} breaks a rule of the client and shows as written"), true)),
    );
    for placeholder in compiled.template.placeholders() {
        if let Some(name) = renamed(&placeholder.name) {
            let now = Placeholder { name, ..placeholder.clone() }.written();
            problems.push(problem(format!("{} is called {now} now", placeholder.written()), true));
        }
    }
    for reference in compiled.template.references() {
        let (known, what, name, place) = match reference {
            Reference::Animation(name) => (&names.animations, "animation", name, "animations.toml"),
            Reference::Condition(name) => (&names.conditions, "condition", name, "conditions.toml"),
            Reference::Image(name) => (&names.images, "image", name, "images/"),
        };
        if !known.contains(name) {
            problems.push(problem(format!("there is no {what} `{name}` in {place}"), false));
        }
    }
    for tag in crate::text::gradient::unread(source) {
        let message = format!(
            "{tag} is no gradient: it takes two colors or more, maybe a shift like `0.5`, then maybe `flow=2s`, \
             or `sweep=0.9s` and maybe `every=2.7s`; a time ends in `ms` or `s`"
        );
        problems.push(problem(message, false));
    }
    Some(compiled.template)
}

/// The name now of a placeholder (`pumbotabasco_ping`, also with its
/// argument) or a permission node (`pumbotabasco:reload`) under the old
/// namespace.
fn renamed(old: &str) -> Option<String> {
    let rest = old.strip_prefix(OLD_NAMESPACE).filter(|rest| rest.starts_with(['_', ':']))?;
    Some(format!("tabasco{rest}"))
}

/// A warning at `key` of `file` for a placeholder or a permission node still
/// under the old namespace, with its name now.
pub fn old_name(file: &str, key: &str, name: &str, problems: &mut Vec<Problem>) {
    if let Some(now) = renamed(name) {
        let message = format!("{name} is called {now} now");
        problems.push(Problem { file: file.into(), key: key.into(), message, line: None, warning: true });
    }
}

/// `when` at `key` names a condition of `conditions.toml`; empty always holds.
pub fn when(file: &str, key: &str, name: &str, names: &Names, problems: &mut Vec<Problem>) {
    if !name.is_empty() && !names.conditions.contains(name) {
        let message = format!("there is no condition `{name}` in conditions.toml");
        problems.push(Problem { file: file.into(), key: key.into(), message, line: None, warning: false });
    }
}

/// A warning for a text at `key` that goes to many players with each change
/// when an animation, a moving gradient or a placeholder in it changes more
/// often than every 5 s; an animation or a gradient faster than
/// `still_below_ms` stands still there.
pub fn fast(
    file: &str,
    key: &str,
    template: &Template,
    derived: &Derived,
    settings: &Settings,
    still_below_ms: u64,
    problems: &mut Vec<Problem>,
) {
    let mut needs = Needs::default();
    derived.needs(template, false, still_below_ms, &mut needs);
    let values = needs.values.iter().filter_map(|(p, _)| {
        let every = values::interval_ms(settings, p);
        (every < CALM_MS).then(|| format!("{} every {every} ms", p.written()))
    });
    let fast: BTreeSet<String> = quicker(&needs, derived, CALM_MS).chain(values).collect();
    if !fast.is_empty() {
        let fast: Vec<String> = fast.into_iter().collect();
        let message = format!(
            "{} change this text more often than every 5 s, and each change goes to every player who sees it",
            fast.join(", ")
        );
        problems.push(Problem { file: file.into(), key: key.into(), message, line: None, warning: true });
    }
}

/// A warning for a text at `key` that each player gets on his own when an
/// animation or a gradient in it moves more often than every 250 ms; one
/// faster than `still_below_ms` stands still there.
pub fn frames(
    file: &str,
    key: &str,
    template: &Template,
    derived: &Derived,
    still_below_ms: u64,
    problems: &mut Vec<Problem>,
) {
    let mut needs = Needs::default();
    derived.needs(template, false, still_below_ms, &mut needs);
    let quick: Vec<String> = quicker(&needs, derived, FRAME_MS).collect();
    if !quick.is_empty() {
        let message = format!(
            "{} change this text more often than every 250 ms; each player gets every frame on his own, so with many players frames drop",
            quick.join(", ")
        );
        problems.push(Problem { file: file.into(), key: key.into(), message, line: None, warning: true });
    }
}

/// The animations and gradients of `needs` that show a new frame or step
/// more often than every `ms`.
fn quicker<'a>(needs: &'a Needs, derived: &'a Derived, ms: u64) -> impl Iterator<Item = String> + 'a {
    let animations = needs.animations.iter().filter_map(move |name| {
        let every = derived.animation(name)?.interval_ms();
        (every < ms).then(|| format!("%animation:{name}% every {every} ms"))
    });
    let gradients = needs.motions.iter().filter(move |(_, every)| *every < ms);
    animations.chain(gradients.map(|(tag, every)| format!("{tag} every {every} ms")))
}

#[cfg(test)]
mod tests {
    use pumbo_common::id::Uuid;
    use pumbo_text::{Color, Component, Content, NamedColor};

    use crate::api::config::{Candidate, Problem};
    use crate::api::{Caps, Edition, GameMode, Player, PlayerEvent, Step, Text, ValueReply};
    use crate::engine::Core;
    use crate::modules::tablist::Tablist;
    use crate::view::Op;

    /// The header a player gets from `header` in `tablist.toml`, with the
    /// images `images` and `config.toml`.
    fn header(header: &str, images: &[&str], config: &str) -> Result<Text, Vec<Problem>> {
        let tablist = format!("header = [\"{header}\"]\nfooter = []\nname = \"{{name}}\"\nsort-by = \"\"\n");
        let files = [("tablist.toml", tablist.as_str()), ("config.toml", config)];
        let candidate = Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())))
            .with_images(images.iter().map(|name| name.to_string()));
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        core.commit(candidate)?;
        let world = "minecraft:overworld".into();
        let alfa =
            Player { uuid: Uuid(1), name: "Alfa".into(), edition: Edition::Java, world, game_mode: GameMode::Survival };
        core.event(PlayerEvent::Join(alfa));
        let Step::Apply(ops) = core.step(0, u32::MAX, true) else { panic!("nothing to send") };
        Ok(ops
            .into_iter()
            .find_map(|op| if let Op::HeaderFooter { header, .. } = op { Some(header) } else { None })
            .expect("a header"))
    }

    /// The part of a component whose own text is `text`.
    fn part<'a>(c: &'a Component, text: &str) -> Option<&'a Component> {
        let own = matches!(&c.content, Content::Text(t) if t == text);
        if own { Some(c) } else { c.extra.iter().find_map(|child| part(child, text)) }
    }

    fn fonts(c: &Component) -> usize {
        usize::from(c.style.font.is_some()) + c.extra.iter().map(fonts).sum::<usize>()
    }

    const ADDRESS: &str = "[resource-pack]\nurl = \"https://example.com/tabasco.zip\"\n";

    #[test]
    fn image_becomes_a_white_glyph_in_the_pack_font() {
        // `a_first` takes the first character, `coin` the next one.
        let shown = header("&6Gold <img:coin> after", &["a_first", "coin"], ADDRESS).expect("good files");
        assert_eq!(shown.plain(), "Gold \u{E001} after");
        let glyph = part(shown.component(), "\u{E001}").expect("the glyph");
        assert_eq!(glyph.style.font.as_deref(), Some("tabasco:img"));
        assert_eq!(glyph.style.color, Some(Color::Named(NamedColor::White)));
        let after = part(shown.component(), " after").expect("the text after it");
        assert_eq!((after.style.font.as_deref(), fonts(shown.component())), (None, 1), "{shown:?}");
    }

    #[test]
    fn unknown_image_is_a_config_error() {
        assert!(header("<img:coin>", &["coin"], ADDRESS).is_ok());
        let refused = header("<img:coin> <img:nope>", &["coin"], ADDRESS).map(|_| ()).expect_err("an unknown image");
        let errors: Vec<String> =
            refused.iter().filter(|p| !p.warning).map(|p| format!("{}: {}: {}", p.file, p.key, p.message)).collect();
        assert_eq!(errors, ["tablist.toml: header[0]: there is no image `nope` in images/"]);
        // Also without an address, so a typo shows before the pack.
        assert!(header("<img:nope>", &["coin"], "").is_err());
    }

    #[test]
    fn without_an_address_an_image_is_empty() {
        for config in ["", "[resource-pack]\nurl = \"\"\n", "[resource-pack]\nurl = \" \"\n"] {
            let shown = header("a<img:coin>b", &["coin"], config).expect("good files");
            assert_eq!((shown.plain(), fonts(shown.component())), ("ab".to_string(), 0), "{config:?}");
        }
    }

    /// A core with `name = "{prefix}{name}"` in the player list, the images
    /// `images` and `config.toml`, and Alfa online.
    fn ranks(images: &[&str], config: &str) -> Core {
        let tablist = "header = []\nfooter = []\nname = \"{prefix}{name}\"\nsort-by = \"\"\n";
        let files = [("tablist.toml", tablist), ("config.toml", config)];
        let candidate = Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())))
            .with_images(images.iter().map(|name| name.to_string()));
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        core.commit(candidate).expect("good files");
        let world = "minecraft:overworld".into();
        let alfa =
            Player { uuid: Uuid(1), name: "Alfa".into(), edition: Edition::Java, world, game_mode: GameMode::Survival };
        core.event(PlayerEvent::Join(alfa));
        core
    }

    /// The name of Alfa in the list once its prefix came as `prefix` at `now_ms`.
    fn rank_name(core: &mut Core, now_ms: u64, prefix: &str) -> Option<Text> {
        core.step(now_ms, 0, true);
        let (ticket, requests) = core.fetch(now_ms, u32::MAX, true)?;
        let reply = |name: &str| match name {
            "pumboperms_prefix" => ValueReply::Value(prefix.into()),
            _ => ValueReply::Unresolved,
        };
        core.values(ticket, requests.iter().map(|r| reply(&r.placeholder.name)).collect(), 0);
        core.serve(u32::MAX).into_iter().find_map(|op| if let Op::TabName { name, .. } = op { name } else { None })
    }

    #[test]
    fn image_in_a_rank_text_shows() {
        let mut core = ranks(&["owner"], ADDRESS);
        let name = rank_name(&mut core, 0, "<img:owner> ").expect("a name");
        assert_eq!(name.plain(), "\u{E000} Alfa");
        let glyph = part(name.component(), "\u{E000}").expect("the glyph");
        assert_eq!(glyph.style.font.as_deref(), Some("tabasco:img"));
        assert_eq!(glyph.style.color, Some(Color::Named(NamedColor::White)));
        // Without an address of the pack it shows nothing, as in any text.
        let mut core = ranks(&["owner"], "");
        assert_eq!(rank_name(&mut core, 0, "<img:owner> ").map(|t| t.plain()), Some(" Alfa".into()));
        assert_eq!(core.notes(), Vec::<String>::new());
    }

    #[test]
    fn unknown_image_in_a_rank_text_shows_nothing_and_logs_once() {
        let mut core = ranks(&["owner"], ADDRESS);
        assert_eq!(rank_name(&mut core, 0, "<img:nope> ").map(|t| t.plain()), Some(" Alfa".into()));
        let mut notes = core.notes();
        assert_eq!(rank_name(&mut core, 5_000, "<img:nope>x ").map(|t| t.plain()), Some("x Alfa".into()));
        notes.extend(core.notes());
        assert_eq!(notes, ["TabascoUI: a rank text shows <img:nope>, and images/ has no nope.png"]);
    }

    /// The warnings of a commit with `name` and `header` in `tablist.toml`.
    fn warnings(name: &str, header: &str, config: &str) -> Vec<String> {
        let tablist = format!("header = [\"{header}\"]\nfooter = []\nname = \"{name}\"\nsort-by = \"\"\n");
        let animations = "[wave]\ninterval-ms = 300\nframes = [\"a\", \"b\"]\n[blink]\ninterval-ms = 100\nframes = [\"a\", \"%animation:wave%\"]\n";
        let files = [("tablist.toml", tablist.as_str()), ("animations.toml", animations), ("config.toml", config)];
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let candidate = Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())));
        let summary = core.commit(candidate).expect("a warning is no error");
        summary.warnings.into_iter().map(|w| format!("{}: {}", w.key, w.message)).collect()
    }

    #[test]
    fn fast_text_in_a_name_warns() {
        let fast = warnings("%animation:wave%{name}", "", "");
        assert!(
            fast.len() == 1 && fast.iter().all(|w| w.starts_with("name: ") && w.contains("%animation:wave%")),
            "{fast:?}"
        );
        let fast = warnings("%server_online% {name}", "", "");
        assert!(
            fast.len() == 1 && fast.iter().all(|w| w.contains("%server_online%") && w.contains("1000 ms")),
            "{fast:?}"
        );
        // Ranks and ping every 5 s, a header, a placeholder asked less often: calm.
        let calm = warnings("{prefix}{name}{suffix} %player_ping%", "%animation:wave% %server_online%", "");
        assert_eq!(calm, Vec::<String>::new());
        assert_eq!(
            warnings("%clan_tag% {name}", "", "[placeholders.refresh]\nclan_tag = 10000\n"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn quick_frames_in_a_text_for_each_player_warn() {
        let quick = warnings("{name}", "%animation:blink% %server_online%", "");
        let only = "header[0]: %animation:blink% every 100 ms change this text more often than every 250 ms";
        assert!(matches!(quick.as_slice(), [one] if one.starts_with(only)), "{quick:?}");
        // A name has the warning of 5 s, which says it already.
        let name = warnings("%animation:blink%{name}", "", "");
        assert!(matches!(name.as_slice(), [one] if one.contains("every 5 s")), "{name:?}");
    }

    #[test]
    fn gradient_it_cannot_read_is_a_config_error() {
        for (written, tag) in [
            ("<gradient:red:blue:flow=2>Hi", "<gradient:red:blue:flow=2>"),
            ("<gradient:red:blue:flow=2s:every=1s>Hi", "<gradient:red:blue:flow=2s:every=1s>"),
            ("<gradient:red:flow=2s>Hi", "<gradient:red:flow=2s>"),
            ("<hover:show_text:'<gradient:red:blue:sweep=fast>a'>Hi", "<gradient:red:blue:sweep=fast>"),
        ] {
            let refused = header(written, &[], "").map(|_| ()).expect_err(written);
            let errors: Vec<String> =
                refused.iter().filter(|p| !p.warning).map(|p| format!("{}: {}", p.key, p.message)).collect();
            let start = format!("header[0]: {tag} is no gradient: ");
            assert!(matches!(errors.as_slice(), [one] if one.starts_with(&start)), "{written}: {errors:?}");
        }
        // Written as text, or with a value that a render fills in, it is no error.
        for written in ["\\\\<gradient:red:flow=2>Hi", "<gradient:red:blue:%x_y%>Hi"] {
            assert_eq!(warnings("{name}", written, ""), Vec::<String>::new(), "{written}");
        }
    }

    #[test]
    fn moving_gradient_warns_like_an_animation() {
        let flow = "<gradient:#ff0000:#0000ff:flow=2s>";
        let header = warnings("{name}", &format!("{flow}Hi"), "");
        let named = |w: &String, key: &str| w.starts_with(key) && w.contains(&format!("{flow} every 200 ms"));
        assert!(
            matches!(header.as_slice(), [one] if named(one, "header[0]: ") && one.contains("every 250 ms")),
            "{header:?}"
        );
        let name = warnings(&format!("{flow}{{name}}"), "", "");
        assert!(matches!(name.as_slice(), [one] if named(one, "name: ") && one.contains("every 5 s")), "{name:?}");
    }

    /// The warnings of a commit of `files`, as `file: key: message`.
    fn warnings_of(files: &[(&str, &str)]) -> Vec<String> {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let candidate = Candidate::from_texts(files.iter().map(|(f, t)| (f.to_string(), t.to_string())));
        let summary = core.commit(candidate).expect("a warning is no error");
        summary.warnings.into_iter().map(|w| format!("{}: {}: {}", w.file, w.key, w.message)).collect()
    }

    #[test]
    fn old_placeholder_name_warns_with_the_new_one() {
        let tablist = "header = [\"%pumbotabasco_online% %tabasco_online%\"]\nfooter = []\nname = \"{name}\"\n";
        let animations = "[wave]\ninterval-ms = 5000\nframes = [\"%pumbotabasco_world%\"]\n";
        let conditions =
            "[lag]\nconditions = [\"%pumbotabasco_tps% < 19\"]\ntrue = \"%pumbotabasco_mspt%\"\nfalse = \"\"\n";
        let files = [("tablist.toml", tablist), ("animations.toml", animations), ("conditions.toml", conditions)];
        let mut found = warnings_of(&files);
        found.sort();
        assert_eq!(
            found,
            [
                "animations.toml: wave.frames[0]: %pumbotabasco_world% is called %tabasco_world% now",
                "conditions.toml: lag.conditions[0]: %pumbotabasco_tps% is called %tabasco_tps% now",
                "conditions.toml: lag.true: %pumbotabasco_mspt% is called %tabasco_mspt% now",
                "tablist.toml: header[0]: %pumbotabasco_online% is called %tabasco_online% now",
            ]
        );
    }

    #[test]
    fn old_placeholder_name_in_the_settings_warns_with_the_new_one() {
        let config = "[placeholders]\nglobal = [\"server_x\", \"pumbotabasco_online\"]\n\
            [placeholders.refresh]\npumbotabasco_ping = 5000\nplayer_ping = 5000\n";
        assert_eq!(
            warnings_of(&[("config.toml", config), ("tablist.toml", "name = \"{name}\"\n")]),
            [
                "config.toml: placeholders.refresh.pumbotabasco_ping: pumbotabasco_ping is called tabasco_ping now",
                "config.toml: placeholders.global[1]: pumbotabasco_online is called tabasco_online now",
            ]
        );
    }

    #[test]
    fn old_permission_in_a_condition_warns_with_the_new_one() {
        let conditions = "[staff]\nconditions = [\"permission:tabasco:cpu\", \"!permission:pumbotabasco:dump\", \
            \"permission:pumbotabasco:reload\"]\ntrue = \"a\"\nfalse = \"b\"\n";
        assert_eq!(
            warnings_of(&[("conditions.toml", conditions)]),
            [
                "conditions.toml: staff.conditions[1]: pumbotabasco:dump is called tabasco:dump now",
                "conditions.toml: staff.conditions[2]: pumbotabasco:reload is called tabasco:reload now",
            ]
        );
    }
}

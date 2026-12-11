//! `animations.toml`: texts shown in turn. The frame is the time divided by
//! the interval, so every player sees the same frame, whenever he joined.
//! After the last frame an animation may rest for a while, showing its rest
//! text, before it starts again. `scroll` moves a text through a window, a
//! character a frame.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::config::meaning::{self, Names};
use crate::config::read::{Problem, read_tree};
use crate::config::types::{AnimationConfig, MIN_REFRESH_MS};
use crate::template::Template;
use crate::text::codes;

pub const FILE: &str = "animations.toml";

/// The frames of one range `{a..b}`, and of `scroll`, at most.
const MAX_FRAMES: usize = 256;
/// The widest window of `scroll`, in characters.
const MAX_WIDTH: usize = 256;

/// An animation, compiled.
#[derive(Debug, Clone)]
pub struct Animation {
    interval_ms: u64,
    frames: Vec<Template>,
    /// The text while it stands: in its pause, and where the place of a text
    /// holds it still.
    rest: Template,
    /// How long it rests after the last frame.
    pause_ms: u64,
    /// Its bit in the animations a render showed; the 64th bit stands for
    /// every animation from the 64th on.
    bit: u64,
}

impl Animation {
    /// Every text it shows: the frames, then the rest text.
    pub fn texts(&self) -> impl Iterator<Item = &Template> {
        self.frames.iter().chain([&self.rest])
    }

    /// The text while it stands still.
    pub fn rest(&self) -> &Template {
        &self.rest
    }

    pub fn interval_ms(&self) -> u64 {
        self.interval_ms
    }

    pub fn bit(&self) -> u64 {
        self.bit
    }

    /// The number of the frame shown at `now_ms`; the number after the last
    /// frame while it rests.
    pub fn index(&self, now_ms: u64) -> usize {
        let frames = u64::try_from(self.frames.len()).unwrap_or(u64::MAX).max(1);
        let run = frames.saturating_mul(self.interval_ms.max(1));
        let at = now_ms % run.saturating_add(self.pause_ms);
        usize::try_from(if at < run { at / self.interval_ms.max(1) } else { frames }).unwrap_or(0)
    }

    /// The text shown at `now_ms`: a frame, or the rest text while it rests.
    pub fn frame(&self, now_ms: u64) -> &Template {
        self.frames.get(self.index(now_ms)).unwrap_or(&self.rest)
    }
}

/// The animations of the tree of `animations.toml`; what is wrong goes to `problems`.
pub fn read(tree: &Value, names: &Names, problems: &mut Vec<Problem>) -> BTreeMap<String, Animation> {
    let configs = match read_tree::<BTreeMap<String, AnimationConfig>>(FILE, tree) {
        Ok((configs, warnings)) => {
            problems.extend(warnings);
            configs
        }
        Err(found) => {
            problems.extend(found);
            return BTreeMap::new();
        }
    };
    let error = |key: String, message: String| Problem { file: FILE.into(), key, message, line: None, warning: false };
    let mut out = BTreeMap::new();
    for (name, config) in configs {
        let interval_ms = config.interval_ms.unwrap_or(if config.scroll.is_some() { 250 } else { 1_000 });
        if interval_ms < MIN_REFRESH_MS {
            problems.push(error(format!("{name}.interval-ms"), format!("at least {MIN_REFRESH_MS} ms")));
        }
        let mut frames = Vec::new();
        match &config.scroll {
            Some(_) if !config.frames.is_empty() => {
                problems.push(error(name.clone(), "takes `frames` or `scroll`, not both".into()));
            }
            Some(text) => frames = scrolled(&name, text, &config, names, problems),
            None if config.frames.is_empty() => {
                problems.push(error(format!("{name}.frames"), "an animation needs at least one frame".into()));
            }
            None => {
                for (i, written) in config.frames.iter().enumerate() {
                    let key = format!("{name}.frames[{i}]");
                    match range(written) {
                        Ok(texts) => {
                            // A range makes frames alike: each of their problems once.
                            let mut found = Vec::new();
                            let compiled =
                                texts.iter().filter_map(|t| meaning::template(FILE, &key, t, names, &mut found));
                            frames.extend(compiled);
                            found.dedup();
                            problems.extend(found);
                        }
                        Err(why) => problems.push(error(key, why)),
                    }
                }
            }
        }
        let rest = config
            .rest
            .as_deref()
            .and_then(|rest| meaning::template(FILE, &format!("{name}.rest"), rest, names, problems));
        let rest = rest.or_else(|| frames.first().cloned()).unwrap_or_default();
        let (interval_ms, pause_ms) = (u64::from(interval_ms), u64::from(config.pause_ms));
        out.insert(name, Animation { interval_ms, frames, rest, pause_ms, bit: 0 });
    }
    for (i, animation) in out.values_mut().enumerate() {
        animation.bit = 1 << i.min(63);
    }
    out
}

/// The frames `frame` stands for: one for each number of its range `{a..b}`,
/// up or down, or the text alone without one. A side of more than one digit
/// that starts with `0` makes every number as wide as the wider side.
fn range(frame: &str) -> Result<Vec<String>, String> {
    let mut found = frame.match_indices('{').filter_map(|(at, _)| {
        let (inside, _) = frame.get(at + 1..)?.split_once('}')?;
        let (from, to) = inside.split_once("..")?;
        let digits = |side: &str| !side.is_empty() && side.bytes().all(|b| b.is_ascii_digit());
        (digits(from) && digits(to)).then(|| (at, at + inside.len() + 2, from, to))
    });
    let Some((start, end, from, to)) = found.next() else { return Ok(vec![frame.to_string()]) };
    if found.next().is_some() {
        return Err("one range `{a..b}` in a frame at most".into());
    }
    let too_many = format!("{{{from}..{to}}} makes more than {MAX_FRAMES} frames");
    let (Ok(a), Ok(b)) = (from.parse::<u64>(), to.parse::<u64>()) else { return Err(too_many) };
    if a.abs_diff(b) >= MAX_FRAMES as u64 {
        return Err(too_many);
    }
    let zeros = [from, to].iter().any(|side| side.len() > 1 && side.starts_with('0'));
    let width = if zeros { from.len().max(to.len()) } else { 0 };
    let numbers: Vec<u64> = if a <= b { (a..=b).collect() } else { (b..=a).rev().collect() };
    let (before, after) = (frame.get(..start).unwrap_or_default(), frame.get(end..).unwrap_or_default());
    Ok(numbers.into_iter().map(|n| format!("{before}{n:0width$}{after}")).collect())
}

/// The frames of animation `name` that scrolls `text`, every character as
/// written; what is wrong goes to `problems`.
fn scrolled(
    name: &str,
    text: &str,
    config: &AnimationConfig,
    names: &Names,
    problems: &mut Vec<Problem>,
) -> Vec<Template> {
    let mut error = |key: &str, message: String| {
        problems.push(Problem { file: FILE.into(), key: format!("{name}.{key}"), message, line: None, warning: false });
    };
    let width = config.width.map(|w| w as usize).filter(|w| (1..=MAX_WIDTH).contains(w));
    if width.is_none() {
        error("width", format!("the width of the window in characters, from 1 to {MAX_WIDTH}"));
    }
    // A code changes the text; `&&` is none, as every `&` shows as written.
    let codes_out = text.replace("&&", "");
    if text.contains(['<', '%', '{', '\\']) || codes::to_tags(&codes_out).0 != codes_out {
        let message = format!(
            "takes plain text, without tags, placeholders, `{{…}}`, `\\` and `&` codes; color it where it shows, like `&e%animation:{name}%`"
        );
        error("scroll", message);
        return Vec::new();
    }
    let count = text.chars().count().saturating_add(config.gap as usize);
    if !(1..=MAX_FRAMES).contains(&count) {
        error("scroll", format!("the text and its gap make {count} frames, from 1 to {MAX_FRAMES}"));
        return Vec::new();
    }
    let Some(width) = width else { return Vec::new() };
    // An `&` stays a character, also where a window joins the end of the text to its start.
    let key = format!("{name}.scroll");
    let windows = windows(text, width, config.gap as usize);
    windows.iter().filter_map(|w| meaning::template(FILE, &key, &w.replace('&', "&&"), names, problems)).collect()
}

/// The windows of `width` characters over `text` and `gap` spaces after it,
/// one starting at each of their characters; a window past the end goes on
/// from the start.
fn windows(text: &str, width: usize, gap: usize) -> Vec<String> {
    let looped: Vec<char> = text.chars().chain(std::iter::repeat_n(' ', gap)).collect();
    (0..looped.len()).map(|start| looped.iter().cycle().skip(start).take(width).collect()).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pumbo_common::id::Uuid;

    use serde_json::json;

    use crate::api::config::{Candidate, Problem};
    use crate::api::{Caps, Edition, GameMode, PLAY, Player, PlayerEvent, STILL, ValueReply};
    use crate::config::meaning::Names;
    use crate::derived::Moment;
    use crate::engine::Core;
    use crate::modules::tablist::Tablist;
    use crate::template::{Fill, compile};
    use crate::view::Op;

    /// The tablist module with a header of one line and `animations.toml`.
    fn commit(header: &str, animations: &str) -> Result<Core, Vec<Problem>> {
        commit_with_images(header, animations, &[])
    }

    /// The same with the images `images` and the address of a pack.
    fn commit_with_images(header: &str, animations: &str, images: &[&str]) -> Result<Core, Vec<Problem>> {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let tablist = format!("header = [\"{header}\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n");
        let config = "[resource-pack]\nurl = \"https://example.com/tabasco.zip\"\n";
        let files = [("tablist.toml", tablist.as_str()), ("animations.toml", animations), ("config.toml", config)];
        let candidate = Candidate::from_texts(files.map(|(f, t)| (f.to_string(), t.to_string())))
            .with_images(images.iter().map(|name| name.to_string()));
        core.commit(candidate).map(|_| core)
    }

    fn join(core: &mut Core, name: &str) {
        let uuid = Uuid(name.bytes().fold(7, |h, b| h.wrapping_mul(31).wrapping_add(u128::from(b))));
        let world = "minecraft:overworld".into();
        let player = Player { uuid, name: name.into(), edition: Edition::Java, world, game_mode: GameMode::Survival };
        core.event(PlayerEvent::Join(player));
    }

    /// A step at `now_ms` with every question answered `v`: the header each
    /// player got, by nick.
    fn headers(core: &mut Core, now_ms: u64) -> BTreeMap<String, String> {
        core.step(now_ms, 0, true);
        while let Some((ticket, requests)) = core.fetch(now_ms, u32::MAX, true) {
            core.values(ticket, vec![ValueReply::Value("v".into()); requests.len()], 0);
        }
        let mut out = BTreeMap::new();
        for op in core.serve(u32::MAX) {
            if let Op::HeaderFooter { viewer, header, .. } = op
                && let Some(player) = core.roster().get(viewer)
            {
                out.insert(player.name.clone(), header.plain());
            }
        }
        out
    }

    fn seen(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs.iter().map(|(nick, header)| (nick.to_string(), header.to_string())).collect()
    }

    /// The header Alfa has at each of `times`: the last one sent stays until another comes.
    fn shown_at(core: &mut Core, times: &[u64]) -> Vec<String> {
        let mut last = String::new();
        let mut out = Vec::new();
        for now_ms in times {
            if let Some(header) = headers(core, *now_ms).remove("Alfa") {
                last = header;
            }
            out.push(last.clone());
        }
        out
    }

    const WAVE: &str = "[wave]\ninterval-ms = 200\nframes = [\"A\", \"B\", \"C\"]\n";

    #[test]
    fn all_players_see_the_same_frame() {
        // A value of each player: one render per player.
        let mut core = commit("%animation:wave% %x_y%", WAVE).expect("good files");
        join(&mut core, "Alfa");
        assert_eq!(headers(&mut core, 0), seen(&[("Alfa", "A v")]));
        join(&mut core, "Beta");
        assert_eq!(headers(&mut core, 350), seen(&[("Alfa", "B v"), ("Beta", "B v")]));
        assert_eq!(headers(&mut core, 1_000), seen(&[("Alfa", "C v"), ("Beta", "C v")]));
        assert_eq!(headers(&mut core, 1_250), seen(&[("Alfa", "A v"), ("Beta", "A v")]));
    }

    #[test]
    fn frame_change_marks_the_text() {
        let mut core = commit("%animation:wave%", WAVE).expect("good files");
        join(&mut core, "Alfa");
        join(&mut core, "Beta");
        assert_eq!(headers(&mut core, 0), seen(&[("Alfa", "A"), ("Beta", "A")]));
        assert_eq!(headers(&mut core, 150), seen(&[]), "the frame is the same");
        // The view serves what is marked: each client, once.
        assert_eq!(headers(&mut core, 200), seen(&[("Alfa", "B"), ("Beta", "B")]));
        assert_eq!(headers(&mut core, 300), seen(&[]));
    }

    #[test]
    fn animation_moves_a_gradient() {
        let name = "<gradient:#ff0000:#0000ff:%animation:shift%>{name}</gradient>";
        let tablist = format!("header = []\nfooter = []\nname = \"{name}\"\nsort-by = \"\"\n");
        let shift = "[shift]\ninterval-ms = 1000\nframes = [\"0\", \"1\"]\n".to_string();
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let files = [("tablist.toml".to_string(), tablist), ("animations.toml".to_string(), shift)];
        let summary = core.commit(Candidate::from_texts(files)).expect("good files");
        // A name that moves more often than every 5 s warns, like any other.
        let warned = summary.warnings.iter().any(|w| w.key == "name" && w.message.contains("%animation:shift%"));
        assert!(warned, "{:?}", summary.warnings);
        join(&mut core, "Ab");
        let ends = |core: &mut Core, now_ms: u64| {
            core.step(now_ms, 0, true);
            let mut names = core.serve(u32::MAX).into_iter().filter_map(|op| match op {
                Op::TabName { name: Some(text), .. } => Some(crate::text::gradient::tests::colors(&text)),
                _ => None,
            });
            names.next_back().map(|c| c.iter().map(|(_, rgb, _)| *rgb).collect::<Vec<_>>())
        };
        assert_eq!(ends(&mut core, 0), Some(vec![Some(0xFF0000), Some(0x0000FF)]));
        assert_eq!(ends(&mut core, 1_000), Some(vec![Some(0x0000FF), Some(0xFF0000)]), "the next frame runs it back");
    }

    /// The file and key of every error.
    fn errors(result: Result<Core, Vec<Problem>>) -> Vec<(String, String)> {
        let problems = result.err().unwrap_or_default();
        problems.into_iter().filter(|p| !p.warning).map(|p| (p.file, p.key)).collect()
    }

    #[test]
    fn unknown_animation_is_a_config_error() {
        let problems = commit("%animation:nope%", WAVE).err().unwrap_or_default();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems.iter().all(|p| (p.file.as_str(), p.key.as_str()) == ("tablist.toml", "header[0]")));
        assert!(problems.iter().all(|p| p.message.contains("animations.toml")), "{problems:?}");
        // In a frame, without frames, too fast, showing itself.
        let file = "[a]\nframes = [\"x\", \"%animation:nope%\"]\n[b]\ninterval-ms = 10\nframes = [\"y\"]\n\
                    [c]\nframes = []\n[d]\nframes = [\"%animation:e%\"]\n[e]\nframes = [\"%animation:d%\"]\n";
        let found = errors(commit("ok", file));
        let keys: Vec<&str> = found.iter().map(|(_, key)| key.as_str()).collect();
        assert_eq!(keys, ["a.frames[1]", "b.interval-ms", "c.frames", "d", "e"], "{found:?}");
        assert!(found.iter().all(|(file, _)| file == "animations.toml"), "{found:?}");
        assert!(commit("%animation:wave%", WAVE).is_ok());
    }

    /// The keys of errors.
    fn keys(found: Vec<(String, String)>) -> Vec<String> {
        found.into_iter().map(|(_, key)| key).collect()
    }

    #[test]
    fn pause_shows_rest_between_runs() {
        let badge = "[badge_owner]\ninterval-ms = 80\nframes = [\"<img:owner_shine{1..9}>\"]\npause-ms = 2160\n\
                     rest = \"<img:owner>\"\n";
        let images: Vec<String> =
            std::iter::once("owner".to_string()).chain((1..=9).map(|i| format!("owner_shine{i}"))).collect();
        let images: Vec<&str> = images.iter().map(String::as_str).collect();
        let mut core = commit_with_images("%animation:badge_owner%", badge, &images).expect("good files");
        join(&mut core, "Alfa");
        // The images take the characters from U+E000 in the order of their names, `owner` first.
        let glyph = |n: u32| char::from_u32(0xE000 + n).map(String::from).unwrap_or_default();
        let shown = shown_at(&mut core, &[0, 640, 720, 2_879, 2_880]);
        assert_eq!(shown, [glyph(1), glyph(9), glyph(0), glyph(0), glyph(1)]);
    }

    #[test]
    fn range_makes_a_frame_for_each_number() {
        let numbered = |from: u32, to: u32, frame: &dyn Fn(u32) -> String| (from..=to).map(frame).collect::<Vec<_>>();
        assert_eq!(super::range("<img:a{1..9}>"), Ok(numbered(1, 9, &|i| format!("<img:a{i}>"))));
        assert_eq!(super::range("{01..09}"), Ok(numbered(1, 9, &|i| format!("0{i}"))));
        assert_eq!(super::range("x{9..7}"), Ok(vec!["x9".to_string(), "x8".into(), "x7".into()]));
        assert_eq!(super::range("{0..10}"), Ok(numbered(0, 10, &|i| i.to_string())));
        assert_eq!(super::range("{8..012}"), Ok(numbered(8, 12, &|i| format!("{i:03}"))));
        assert_eq!(super::range("{a..b} {1.9} {name}"), Ok(vec!["{a..b} {1.9} {name}".to_string()]));
        assert_eq!(super::range("{1..256}").map(|frames| frames.len()), Ok(256));
        // More than 256 numbers, or two ranges in one frame, is an error of that frame.
        let file = "[a]\nframes = [\"x\", \"{1..257}\"]\n[b]\nframes = [\"{1..2}{3..4}\"]\n";
        assert_eq!(keys(errors(commit("ok", file))), ["a.frames[1]", "b.frames[0]"]);
        // Outside the frames a range is text.
        let mut core = commit("{1..3} %animation:n%", "[n]\nframes = [\"{1..3}\"]\n").expect("good files");
        join(&mut core, "Alfa");
        assert_eq!(shown_at(&mut core, &[0, 1_000, 2_000]), ["{1..3} 1", "{1..3} 2", "{1..3} 3"]);
    }

    #[test]
    fn rest_is_the_first_frame_without_one() {
        let file = "[wave]\ninterval-ms = 100\nframes = [\"A\", \"B\"]\npause-ms = 1000\n";
        let mut core = commit("%animation:wave%", file).expect("good files");
        join(&mut core, "Alfa");
        assert_eq!(shown_at(&mut core, &[0, 100, 200, 1_199, 1_200, 1_300]), ["A", "B", "A", "A", "A", "B"]);
    }

    #[test]
    fn scroll_moves_a_window() {
        let windows = super::windows("Vote daily for keys", 11, 2);
        assert_eq!(windows.len(), 21);
        assert_eq!([&windows[0], &windows[1], &windows[20]], ["Vote daily ", "ote daily f", " Vote daily"]);
        // A window each 250 ms without `interval-ms`.
        let mut core =
            commit("[%animation:news%]", "[news]\nscroll = \"Vote daily for keys\"\nwidth = 11\n").expect("good files");
        join(&mut core, "Alfa");
        let shown = shown_at(&mut core, &[0, 249, 250, 5_000, 5_250]);
        assert_eq!(shown, ["[Vote daily ]", "[Vote daily ]", "[ote daily f]", "[ Vote daily]", "[Vote daily ]"]);
    }

    #[test]
    fn scroll_takes_plain_text_only() {
        for text in ["&eNews", "<red>x", "%tabasco_online%", "{name}", "a\\\\b"] {
            let file = format!("[news]\nscroll = \"{text}\"\nwidth = 5\n");
            assert_eq!(keys(errors(commit("ok", &file))), ["news.scroll"], "{text}");
        }
        // An `&` that makes no code is text, also where the window joins the end to the start.
        let mut core =
            commit("%animation:news%", "[news]\nscroll = \"e & &\"\nwidth = 5\ngap = 0\n").expect("good files");
        join(&mut core, "Alfa");
        let shown = shown_at(&mut core, &[0, 250, 500, 750, 1_000]);
        assert_eq!(shown, ["e & &", " & &e", "& &e ", " &e &", "&e & "]);
        // At most 256 windows.
        let long = format!("[news]\nscroll = \"{}\"\nwidth = 5\n", "x".repeat(255));
        assert_eq!(keys(errors(commit("ok", &long))), ["news.scroll"]);
    }

    #[test]
    fn frames_and_scroll_exclude_each_other() {
        let both = "[news]\nframes = [\"a\"]\nscroll = \"b\"\nwidth = 1\n";
        assert_eq!(keys(errors(commit("ok", both))), ["news"]);
    }

    #[test]
    fn scroll_needs_a_width() {
        assert_eq!(keys(errors(commit("ok", "[news]\nscroll = \"abc\"\n"))), ["news.width"]);
        assert_eq!(keys(errors(commit("ok", "[news]\nscroll = \"abc\"\nwidth = 0\n"))), ["news.width"]);
    }

    /// `%animation:a%` of `file` filled at `now_ms` where animations faster than `still_below_ms` stand still.
    fn filled(file: &str, now_ms: u64, still_below_ms: u64) -> String {
        let tree = crate::config::format::parse(file).expect("a tree");
        let animations = tree.as_object().map(|tables| tables.keys().cloned().collect()).unwrap_or_default();
        let mut problems = Vec::new();
        let derived = crate::derived::read(&tree, &json!({}), &Names { animations, ..Names::default() }, &mut problems);
        assert_eq!(problems, Vec::new());
        let template = compile("%animation:a%").expect("compiles").template;
        let at = Moment { now_ms, still_below_ms };
        derived.fill(&template, &[], true, at, &|_| Fill::Unresolved).expect("nothing waits")
    }

    #[test]
    fn fast_animation_rests_where_it_stands() {
        let file = "[a]\ninterval-ms = 80\nframes = [\"1\", \"2\", \"3\"]\nrest = \"R\"\n";
        for now_ms in [0, 80, 160, 1_000] {
            assert_eq!([filled(file, now_ms, 1_000), filled(file, now_ms, STILL)], ["R", "R"], "{now_ms}");
        }
        assert_eq!([0, 80, 160].map(|now_ms| filled(file, now_ms, PLAY)), ["1", "2", "3"]);
    }

    #[test]
    fn animation_of_a_second_plays_under_the_tag_rule() {
        let file = "[a]\ninterval-ms = 1000\nframes = [\"1\", \"2\"]\nrest = \"R\"\n";
        assert_eq!([0, 1_000, 2_000].map(|now_ms| filled(file, now_ms, 1_000)), ["1", "2", "1"]);
    }
}

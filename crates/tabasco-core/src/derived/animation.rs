//! `animations.toml`: texts shown in turn. The frame is the time divided by
//! the interval, so every player sees the same frame, whenever he joined.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::config::meaning::{self, Names};
use crate::config::read::{Problem, read_tree};
use crate::config::types::{AnimationConfig, MIN_REFRESH_MS};
use crate::template::Template;

pub const FILE: &str = "animations.toml";

/// An animation, compiled.
#[derive(Debug, Clone)]
pub struct Animation {
    interval_ms: u64,
    frames: Vec<Template>,
    /// Its bit in the animations a render showed; the 64th bit stands for
    /// every animation from the 64th on.
    bit: u64,
}

impl Animation {
    pub fn frames(&self) -> impl Iterator<Item = &Template> {
        self.frames.iter()
    }

    pub fn interval_ms(&self) -> u64 {
        self.interval_ms
    }

    pub fn bit(&self) -> u64 {
        self.bit
    }

    /// The number of the frame shown at `now_ms`.
    pub fn index(&self, now_ms: u64) -> usize {
        let frames = u64::try_from(self.frames.len()).unwrap_or(u64::MAX).max(1);
        usize::try_from(now_ms / self.interval_ms.max(1) % frames).unwrap_or(0)
    }

    /// The frame shown at `now_ms`.
    pub fn frame(&self, now_ms: u64) -> Option<&Template> {
        self.frames.get(self.index(now_ms))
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
        if config.interval_ms < MIN_REFRESH_MS {
            problems.push(error(format!("{name}.interval-ms"), format!("at least {MIN_REFRESH_MS} ms")));
        }
        if config.frames.is_empty() {
            problems.push(error(format!("{name}.frames"), "an animation needs at least one frame".into()));
        }
        let frames = config.frames.iter().enumerate();
        let frames = frames
            .filter_map(|(i, frame)| meaning::template(FILE, &format!("{name}.frames[{i}]"), frame, names, problems))
            .collect();
        out.insert(name, Animation { interval_ms: u64::from(config.interval_ms), frames, bit: 0 });
    }
    for (i, animation) in out.values_mut().enumerate() {
        animation.bit = 1 << i.min(63);
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pumbo_common::id::Uuid;

    use crate::api::config::{Candidate, Problem};
    use crate::api::{Caps, Edition, GameMode, Player, PlayerEvent, ValueReply};
    use crate::engine::Core;
    use crate::modules::tablist::Tablist;
    use crate::view::Op;

    /// The tablist module with a header of one line and `animations.toml`.
    fn commit(header: &str, animations: &str) -> Result<Core, Vec<Problem>> {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Tablist::default())]);
        let tablist = format!("header = [\"{header}\"]\nfooter = []\nname = \"\"\nsort-by = \"\"\n");
        let files = [("tablist.toml".to_string(), tablist), ("animations.toml".to_string(), animations.to_string())];
        core.commit(Candidate::from_texts(files)).map(|_| core)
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
}

//! `actionbar`: one line above the hotbar that stays on the screen, for a HUD
//! that a resource pack may move with a core shader. A player sees the first
//! bar whose `when` holds for him; its text is a template for everyone, his
//! own where a value or the choice is his own. The view sends it again before
//! the client fades it, and nothing when it ends.

mod config;

use std::collections::BTreeMap;

use serde_json::Value;

pub use self::config::{ActionbarConfig, Bar};
use crate::api::config::{Problem, read_tree, schema_of};
use crate::api::{
    Kind, Module, ModuleIn, ModuleOut, Object, ObjectKey, PLAY, PlayerChange, PlayerId, Scope, SlotId, Text,
};

const FILE: &str = "actionbar.toml";
/// The slot of the choice of a bar; the text of bar `b` is slot `b + 1`.
const WHEN: SlotId = 0;

#[derive(Debug, Default)]
pub struct Actionbar {
    /// Off until a configuration comes, and while its feature is off.
    on: bool,
    config: ActionbarConfig,
    /// Rendered texts, by scope and slot.
    texts: BTreeMap<(Scope, SlotId), Text>,
    /// The bar shown, for everyone or for a viewer; `None` when no bar holds.
    chosen: BTreeMap<Scope, Option<usize>>,
}

fn read(section: &Value) -> Result<(ActionbarConfig, Vec<Problem>), Vec<Problem>> {
    read_tree::<ActionbarConfig>(FILE, section)
}

fn slot(bar: usize) -> SlotId {
    SlotId::try_from(bar).unwrap_or(SlotId::MAX).saturating_add(1)
}

/// No action bar for one viewer while the others see the one for everyone.
fn none() -> Option<Object> {
    Some(Object::ActionBar(Text::new("").ok()?))
}

impl Module for Actionbar {
    fn file(&self) -> Option<&'static str> {
        Some(FILE)
    }

    fn schema(&self) -> Value {
        schema_of::<ActionbarConfig>()
    }

    fn templates(&self, section: &Value) -> Vec<(String, String)> {
        let Ok((config, _)) = read(section) else { return Vec::new() };
        config.bars.iter().enumerate().map(|(b, bar)| (format!("bars[{b}].text"), bar.text.clone())).collect()
    }

    /// Each viewer gets his own bar.
    fn each_viewer(&self, _key: &str) -> bool {
        true
    }

    fn when(&self, section: &Value) -> Vec<(String, String)> {
        let Ok((config, _)) = read(section) else { return Vec::new() };
        config.bars.iter().enumerate().map(|(b, bar)| (format!("bars[{b}].when"), bar.when.clone())).collect()
    }

    /// A player may hide it (`/ui toggle actionbar`).
    fn toggle(&self) -> Option<Kind> {
        Some(Kind::ActionBar)
    }

    fn check(&self, section: &Value) -> Vec<Problem> {
        match read(section) {
            Ok((_, warnings)) => warnings,
            Err(problems) => problems,
        }
    }

    fn handle(&mut self, message: &ModuleIn, out: &mut Vec<ModuleOut>) {
        match message {
            ModuleIn::Configure(section) => self.configure(section, out),
            ModuleIn::Player(PlayerChange::Left(id)) => {
                self.texts.retain(|(scope, _), _| *scope != Scope::Viewer(*id));
                self.chosen.remove(&Scope::Viewer(*id));
            }
            ModuleIn::Chosen { scope, index, .. } if self.on => {
                self.chosen.insert(*scope, *index);
                self.show(*scope, out);
            }
            ModuleIn::Rendered { slot, scope, text } if self.on => {
                self.texts.insert((*scope, *slot), text.clone());
                self.show(*scope, out);
            }
            _ => {}
        }
    }
}

impl Actionbar {
    /// A new configuration: everything is stated again, since the core starts
    /// the new state empty. `null` turns the module off.
    fn configure(&mut self, section: &Value, out: &mut Vec<ModuleOut>) {
        if self.on {
            let slots = std::iter::once(WHEN).chain((0..self.config.bars.len()).map(slot));
            out.extend(slots.map(|slot| ModuleOut::Unwatch { slot, scope: Scope::Global }));
        }
        self.texts.clear();
        self.chosen.clear();
        self.on = !section.is_null();
        if !self.on {
            return;
        }
        self.config = read(section).map(|(config, _)| config).unwrap_or_default();
        if !self.config.bars.is_empty() {
            let when = self.config.bars.iter().map(|bar| bar.when.clone()).collect();
            out.push(ModuleOut::Choose { slot: WHEN, when, scope: Scope::Global });
        }
        for (b, bar) in self.config.bars.iter().enumerate() {
            let template = bar.text.clone();
            out.push(ModuleOut::Watch {
                slot: slot(b),
                template,
                scope: Scope::Global,
                args: Vec::new(),
                quiet: false,
                still_below_ms: PLAY,
            });
        }
        self.show(Scope::Global, out);
    }

    fn show(&self, scope: Scope, out: &mut Vec<ModuleOut>) {
        let viewer = match scope {
            Scope::Viewer(viewer) | Scope::Target(viewer) => viewer,
            Scope::Global => {
                match self.content(None) {
                    Some(Some(object)) => out.push(ModuleOut::Put { object, scope }),
                    Some(None) => out.push(ModuleOut::Drop { key: ObjectKey::ActionBar, scope }),
                    None => {}
                }
                // What each viewer with a text or a choice of his own sees apart from it.
                let own = |scope: &Scope| if let Scope::Viewer(v) = scope { Some(*v) } else { None };
                let mut viewers: Vec<PlayerId> = self
                    .texts
                    .keys()
                    .filter_map(|(scope, _)| own(scope))
                    .chain(self.chosen.keys().filter_map(own))
                    .collect();
                viewers.dedup();
                for viewer in viewers {
                    self.show(Scope::Viewer(viewer), out);
                }
                return;
            }
        };
        let scope = Scope::Viewer(viewer);
        if self.texts.range((scope, SlotId::MIN)..=(scope, SlotId::MAX)).next().is_none()
            && !self.chosen.contains_key(&scope)
        {
            out.push(ModuleOut::Drop { key: ObjectKey::ActionBar, scope });
        } else if let Some(object) = self.content(Some(viewer)) {
            out.extend(object.or_else(none).map(|object| ModuleOut::Put { object, scope }));
        }
    }

    /// The bar `viewer` sees (`None`: everyone): `None` while the choice or
    /// its text waits for values, `Some(None)` when no bar holds.
    fn content(&self, viewer: Option<PlayerId>) -> Option<Option<Object>> {
        let own = viewer.and_then(|v| self.chosen.get(&Scope::Viewer(v)));
        let Some(b) = own.or_else(|| self.chosen.get(&Scope::Global)).copied()? else { return Some(None) };
        let own = viewer.and_then(|v| self.texts.get(&(Scope::Viewer(v), slot(b))));
        let text = own.or_else(|| self.texts.get(&(Scope::Global, slot(b)))).cloned()?;
        Some(Some(Object::ActionBar(text)))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pumbo_common::id::Uuid;

    use super::*;
    use crate::api::config::Candidate;
    use crate::api::{Caps, Edition, GameMode, Player, PlayerEvent, ValueReply};
    use crate::engine::Core;
    use crate::view::Op;

    const ON: (&str, &str) = ("config.toml", "[features]\nactionbar = true\n");

    fn core(files: &[(&str, &str)]) -> Core {
        let mut core = Core::new(Caps::pumpkin(), vec![Box::new(Actionbar::default())]);
        let files = std::iter::once(&ON).chain(files).map(|(file, text)| (file.to_string(), text.to_string()));
        core.commit(Candidate::from_texts(files)).expect("good files");
        core
    }

    fn join(core: &mut Core, name: &str) -> Uuid {
        let uuid = Uuid(u128::from(name.bytes().fold(7_u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(b)))));
        core.event(PlayerEvent::Join(Player {
            uuid,
            name: name.into(),
            edition: Edition::Java,
            world: "minecraft:overworld".into(),
            game_mode: GameMode::Survival,
        }));
        uuid
    }

    /// Every operation at `now_ms`, after the questions of that time got
    /// `value(nick, placeholder)` (unresolved without one).
    fn run(core: &mut Core, now_ms: u64, value: impl Fn(&str, &str) -> Option<String>) -> Vec<Op> {
        core.step(now_ms, 0, true);
        while let Some((ticket, requests)) = core.fetch(now_ms, u32::MAX, true) {
            let replies = requests
                .iter()
                .map(|r| {
                    let nick = r.player.and_then(|p| core.roster().get(p)).map(|p| p.name.clone()).unwrap_or_default();
                    value(&nick, &r.placeholder.name).map_or(ValueReply::Unresolved, ValueReply::Value)
                })
                .collect();
            core.values(ticket, replies, 0);
        }
        let mut out = Vec::new();
        loop {
            let ops = core.serve(u32::MAX);
            if ops.is_empty() {
                return out;
            }
            out.extend(ops);
        }
    }

    fn nothing(_: &str, _: &str) -> Option<String> {
        None
    }

    /// The action bars of every operation at `now_ms`, as nick and plain text.
    fn at(core: &mut Core, now_ms: u64, value: impl Fn(&str, &str) -> Option<String>) -> Vec<(String, String)> {
        let ops = run(core, now_ms, value);
        bars(core, &ops)
    }

    /// The action bars in `ops`, as nick and plain text.
    fn bars(core: &Core, ops: &[Op]) -> Vec<(String, String)> {
        ops.iter()
            .filter_map(|op| match op {
                Op::ActionBar { viewer, text } => Some((core.roster().get(*viewer)?.name.clone(), text.plain())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn name_slot_in_a_bar_is_the_viewer() {
        let mut core = core(&[("actionbar.toml", "[[bars]]\ntext = \"Hi {name}\"\n")]);
        join(&mut core, "Alfa");
        join(&mut core, "Beta");
        let mut shown = at(&mut core, 0, nothing);
        shown.sort();
        assert_eq!(shown, [("Alfa".to_string(), "Hi Alfa".to_string()), ("Beta".to_string(), "Hi Beta".to_string())]);
    }

    #[test]
    fn bar_goes_again_before_it_fades() {
        let mut core = core(&[("actionbar.toml", "[[bars]]\ntext = \"HUD %x_n%\"\n")]);
        join(&mut core, "Alfa");
        let n = |n: &'static str| move |_: &str, _: &str| Some(n.to_string());
        let hud = |n: &str| vec![("Alfa".to_string(), format!("HUD {n}"))];
        assert_eq!(at(&mut core, 0, n("1")), hud("1"));
        assert_eq!(at(&mut core, 900, n("1")), []);
        // A new value goes at once and starts the count again.
        assert_eq!(at(&mut core, 1_000, n("2")), hud("2"));
        assert_eq!(at(&mut core, 2_499, n("2")), []);
        // 30 ticks after it went the client still shows it fully: it goes again.
        assert_eq!(at(&mut core, 2_500, n("2")), hud("2"));
        assert_eq!(at(&mut core, 3_999, n("2")), []);
        assert_eq!(at(&mut core, 4_000, n("2")), hud("2"));
    }

    #[test]
    fn pause_stops_the_bar_for_the_given_seconds() {
        let mut core = core(&[("actionbar.toml", "[[bars]]\ntext = \"HUD %x_n%\"\n")]);
        let alfa = join(&mut core, "Alfa");
        let n = |n: &'static str| move |_: &str, _: &str| Some(n.to_string());
        let hud = |n: &str| vec![("Alfa".to_string(), format!("HUD {n}"))];
        assert_eq!(at(&mut core, 0, n("1")), hud("1"));
        // Another plugin holds the action bar of Alfa for 5 s: neither a new
        // text nor the same one again goes meanwhile.
        core.event(PlayerEvent::ActionBarPause { uuid: alfa, ms: 5_000 });
        assert_eq!(at(&mut core, 100, n("1")), []);
        assert_eq!(at(&mut core, 1_000, n("2")), []);
        assert_eq!(at(&mut core, 3_000, n("2")), []);
        assert_eq!(at(&mut core, 5_099, n("2")), []);
        // The pause ends: the newest text goes at once, then again in time.
        assert_eq!(at(&mut core, 5_100, n("2")), hud("2"));
        assert_eq!(at(&mut core, 6_599, n("2")), []);
        assert_eq!(at(&mut core, 6_600, n("2")), hud("2"));
        // A pause of a player who is not online changes nothing.
        core.event(PlayerEvent::ActionBarPause { uuid: Uuid(1), ms: 5_000 });
        assert_eq!(at(&mut core, 8_100, n("2")), hud("2"));
    }

    #[test]
    fn nothing_is_sent_when_the_bar_ends() {
        let mut core = core(&[("actionbar.toml", "[[bars]]\ntext = \"HUD\"\n")]);
        let alfa = join(&mut core, "Alfa");
        assert_eq!(at(&mut core, 0, nothing).len(), 1);
        // Alfa hides it: nothing goes, no empty text either, and nothing later.
        assert!(core.hide(alfa, Kind::ActionBar, true));
        assert_eq!(run(&mut core, 100, nothing), []);
        assert_eq!(run(&mut core, 5_000, nothing), []);
        // Shown again, it goes at once.
        core.hide(alfa, Kind::ActionBar, false);
        assert_eq!(at(&mut core, 5_100, nothing).len(), 1);
        // The feature goes off: nothing goes when it ends, nor later.
        let off = [("actionbar.toml".to_string(), "[[bars]]\ntext = \"HUD\"\n".to_string())];
        core.commit(Candidate::from_texts(off)).expect("good files");
        assert_eq!(run(&mut core, 5_200, nothing), []);
        assert_eq!(run(&mut core, 9_000, nothing), []);
        // A text that renders empty is no action bar.
        let mut core = self::core(&[("actionbar.toml", "[[bars]]\ntext = \"%x_y%\"\n")]);
        join(&mut core, "Alfa");
        assert_eq!(run(&mut core, 0, |_, _| Some(String::new())), []);
    }

    #[test]
    fn first_matching_bar_is_shown() {
        let file = "[[bars]]\nwhen = \"vip\"\ntext = \"VIP\"\n\n[[bars]]\ntext = \"Base\"\n";
        let conditions = "[vip]\nconditions = [\"%x_rank% = admin\"]\n";
        let mut core = core(&[("actionbar.toml", file), ("conditions.toml", conditions)]);
        join(&mut core, "Alfa");
        join(&mut core, "Beta");
        let rank = |admins: &'static [&'static str]| {
            move |nick: &str, _: &str| Some(if admins.contains(&nick) { "admin" } else { "guest" }.to_string())
        };
        let shown = |core: &Core, ops: &[Op]| bars(core, ops).into_iter().collect::<BTreeMap<_, _>>();
        let ops = run(&mut core, 0, rank(&["Alfa"]));
        let wanted = [("Alfa", "VIP"), ("Beta", "Base")].map(|(n, t)| (n.to_string(), t.to_string()));
        assert_eq!(shown(&core, &ops), BTreeMap::from(wanted), "{ops:?}");
        // A new rank chooses again.
        let ops = run(&mut core, 1_000, rank(&["Alfa", "Beta"]));
        assert_eq!(shown(&core, &ops).get("Beta").map(String::as_str), Some("VIP"), "{ops:?}");
        // When no bar holds, nothing goes.
        let mut core = self::core(&[
            ("actionbar.toml", "[[bars]]\nwhen = \"vip\"\ntext = \"VIP\"\n"),
            ("conditions.toml", conditions),
        ]);
        join(&mut core, "Beta");
        assert_eq!(run(&mut core, 0, rank(&[])), []);
    }

    #[test]
    fn bar_text_goes_out_as_written() {
        let file = "[[bars]]\ntext = \"<color:#4e5c24>HUD</color> %x_coins% \"\n";
        let mut core = core(&[("actionbar.toml", file)]);
        join(&mut core, "Alfa");
        let ops = run(&mut core, 0, |_, _| Some("5".into()));
        let markup: Vec<&str> = ops
            .iter()
            .filter_map(|op| if let Op::ActionBar { text, .. } = op { Some(text.markup()) } else { None })
            .collect();
        assert_eq!(markup, ["<color:#4e5c24>HUD</color> 5 "], "{ops:?}");
    }
}

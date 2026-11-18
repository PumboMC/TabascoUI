//! A module for the tests that shows every kind of object at once and changes
//! them whenever a player joins, leaves or changes world. What it shows
//! depends only on who is online and where, so a test can tell from the
//! server alone what every client should hold.

use std::collections::BTreeMap;

use pumbo_tabasco_core::api::{
    Bar, BarColor, BarStyle, Module, ModuleIn, ModuleOut, Object, ObjectKey, PlayerChange, PlayerId, Scope, Tag, Text,
};
use pumbo_text::NamedColor;

pub const NETHER: &str = "minecraft:the_nether";

/// The slot of the name in the player list.
const NAME: u32 = 1;

#[derive(Debug, Default)]
pub struct Probe {
    /// Nick and world of every player online.
    players: BTreeMap<PlayerId, (String, String)>,
}

fn text(markup: &str) -> Option<Text> {
    Text::new(markup).ok()
}

fn bar(title: &str, progress: f32, color: BarColor) -> Option<Object> {
    Some(Object::Bar {
        index: match color {
            BarColor::Green => 0,
            BarColor::Red => 1,
            _ => 2,
        },
        bar: Bar { title: text(title)?, progress: progress.min(1.0), color, style: BarStyle::Notches10 },
    })
}

impl Module for Probe {
    fn handle(&mut self, message: &ModuleIn, out: &mut Vec<ModuleOut>) {
        match message {
            ModuleIn::Player(PlayerChange::Joined { id, player }) => {
                self.players.insert(*id, (player.name.clone(), player.world.clone()));
            }
            ModuleIn::Player(PlayerChange::Left(id)) => {
                self.players.remove(id);
            }
            ModuleIn::Player(PlayerChange::World { id, world }) => {
                if let Some(player) = self.players.get_mut(id) {
                    player.1.clone_from(world);
                }
            }
            // No file of its own: nothing to configure.
            ModuleIn::Player(PlayerChange::GameMode { .. }) | ModuleIn::Configure(_) => return,
            ModuleIn::Rendered { slot, scope, text } => {
                if *slot == NAME {
                    out.push(ModuleOut::Put { object: Object::TabName(text.clone()), scope: *scope });
                }
                return;
            }
        }
        self.everything(out);
    }
}

impl Probe {
    /// Every object, for the players as they are now.
    fn everything(&self, out: &mut Vec<ModuleOut>) -> Option<()> {
        let mut names: Vec<&str> = self.players.values().map(|(name, _)| name.as_str()).collect();
        names.sort();
        let n = names.len();
        let overworld = self.players.values().filter(|(_, world)| world != NETHER).count();
        let header = text(&format!("<gold>Online: {n}"))?;
        let footer = text(&names.join(", "))?;
        let lines = names.iter().take(15).map(|name| text(name)).collect::<Option<Vec<_>>>()?;
        let mut put = vec![
            (Object::HeaderFooter { header, footer }, Scope::Global),
            (Object::Sidebar { title: text("<bold>Players")?, lines }, Scope::Global),
            (bar(&format!("Online {n}"), n as f32 / 10.0, BarColor::Green)?, Scope::Global),
            (bar(&format!("Overworld {overworld}"), overworld as f32 / 10.0, BarColor::Blue)?, Scope::Global),
            (Object::ActionBar(text(&format!("Online {n}"))?), Scope::Global),
        ];
        for (id, (name, world)) in &self.players {
            let nether = world == NETHER;
            if nether {
                put.push((bar("Nether", 1.0, BarColor::Red)?, Scope::Viewer(*id)));
            } else {
                out.push(ModuleOut::Drop { key: ObjectKey::Bar(1), scope: Scope::Viewer(*id) });
            }
            let prefix = text(if nether { "<red>[N] " } else { "<green>[O] " })?;
            let color = if nether { NamedColor::Red } else { NamedColor::Green };
            put.push((Object::Nametag(Tag { prefix, suffix: text("")?, color }), Scope::Target(*id)));
            put.push((Object::TabOrder(i32::from(nether)), Scope::Target(*id)));
            let args = vec![("world".into(), (if nether { "N" } else { "O" }).into()), ("name".into(), name.clone())];
            out.push(ModuleOut::Watch {
                slot: NAME,
                template: "&7[{world}] {name}".into(),
                scope: Scope::Target(*id),
                args,
            });
        }
        out.extend(put.into_iter().map(|(object, scope)| ModuleOut::Put { object, scope }));
        Some(())
    }
}

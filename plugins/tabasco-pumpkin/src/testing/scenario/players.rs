//! Actors for players: join, leave, the same UUID back, a leave without an
//! event, a world change and a respawn.

use super::Stack;
use super::chat::MESSAGES;
use super::teams::{Owner, TeamAct};
use crate::testing::FakeHost;
use crate::testing::fake_perms::PermsMode;
use crate::testing::fake_pie::PieMode;
use crate::testing::probe_module::NETHER;

const OVERWORLD: &str = "minecraft:overworld";
/// Two nicks differ only by case.
pub const NICKS: [&str; 5] = ["Alfa", "Beta", "Gamma", "Delta", "alfa"];

/// One thing a player or the server does; the number picks the nick.
#[derive(Debug, Clone, Copy)]
pub enum Act {
    Join(usize),
    Leave(usize),
    /// The connection ends and the same UUID comes back.
    Rejoin(usize),
    /// The connection ends during a world change: no event (`World::remove_player`).
    LeaveSilently(usize),
    /// A teleport into the other world.
    World(usize),
    /// Death and respawn in the overworld.
    Respawn(usize),
    Ticks(u8),
    /// The owner reloads one of the configurations of [`super::reload::CONFIGS`].
    Reload(usize),
    /// The owner unloads the plugin and loads it again.
    Restart,
    /// PumpkinPIE answers, refuses, fails or is gone (`None`).
    Pie(Option<PieMode>),
    /// PumboPerms answers, says `proxy-rules`, is busy or is gone (`None`).
    Perms(Option<PermsMode>),
    /// PumpkinPIE asks for `%pumbotabasco_world%` of a player.
    OnRequest(usize),
    /// The client of a player stops reading.
    Stall(usize),
    /// A team of the console or of another plugin takes a player in or lets him go.
    Team(Owner, TeamAct),
    /// The entry of a scoreboard line joins (`true`) or leaves such a team.
    Line(Owner, u8, bool),
    /// A player writes one of [`MESSAGES`] in chat.
    Chat(usize, usize),
}

impl Stack {
    pub fn act(&mut self, act: &Act) {
        let nick = |i: &usize| NICKS.get(*i).copied().unwrap_or("Alfa");
        let online = |host: &FakeHost, i: &usize| {
            let uuid = FakeHost::uuid_of(nick(i));
            host.player(uuid).map(|p| (uuid, p.facts.dimension.clone()))
        };
        match act {
            Act::Join(i) => {
                if online(&self.host, i).is_none() {
                    self.host.join(nick(i));
                }
            }
            Act::Leave(i) => {
                if let Some((uuid, _)) = online(&self.host, i) {
                    self.host.leave(uuid);
                }
            }
            Act::Rejoin(i) => {
                if let Some((uuid, _)) = online(&self.host, i) {
                    self.host.leave(uuid);
                }
                self.host.join(nick(i));
            }
            Act::LeaveSilently(i) => {
                if let Some((uuid, _)) = online(&self.host, i) {
                    self.host.leave_during_world_change(uuid);
                }
            }
            Act::World(i) => {
                if let Some((uuid, world)) = online(&self.host, i) {
                    self.host.change_world(uuid, if world == NETHER { OVERWORLD } else { NETHER });
                }
            }
            Act::Respawn(i) => {
                if let Some((uuid, _)) = online(&self.host, i) {
                    self.host.respawn(uuid, OVERWORLD);
                }
            }
            Act::Ticks(n) => self.ticks(u32::from(*n)),
            Act::Reload(i) => self.reload(*i),
            Act::Restart => self.restart(),
            Act::Pie(mode) => self.pie(*mode),
            Act::Perms(mode) => self.perms(*mode),
            Act::OnRequest(i) => {
                self.on_request("world", Some(nick(i)));
            }
            Act::Stall(i) => self.stall(nick(i)),
            Act::Team(owner, what) => self.team(*owner, *what),
            Act::Line(owner, line, join) => self.line_entry(*owner, *line, *join),
            Act::Chat(i, m) => {
                self.say(nick(i), MESSAGES.get(*m).copied().unwrap_or("hello"));
            }
        }
    }
}

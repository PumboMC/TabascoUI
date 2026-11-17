//! Boss bars: a bar of its own on the server for every viewer, kept under the
//! exact player id that asked for it. The server keeps the UUIDs of a bar
//! across a leave, so a bar of an earlier connection would send updates of a
//! bar the new client does not know (T7, T8): bars of a UUID go when it joins
//! again and when it leaves.

use std::cell::RefCell;
use std::collections::BTreeMap;

use pumbo_common::id::Uuid;
use pumbo_tabasco_core::api::{self, PlayerId, Text};

use super::host::{BarColor, BarId, BarLook, BarStyle, Host};
use super::state::{State, with};

/// The bars on the server, by viewer and place.
#[derive(Debug, Default)]
pub struct Bars {
    handles: BTreeMap<(PlayerId, u8), (Uuid, BarId)>,
}

impl Bars {
    pub fn is_empty(&self) -> bool {
        self.handles.is_empty()
    }

    fn take_uuid(&mut self, uuid: Uuid) -> Vec<BarId> {
        let (gone, kept) = std::mem::take(&mut self.handles).into_iter().partition(|(_, (u, _))| *u == uuid);
        self.handles = kept;
        gone.into_values().map(|(_, bar)| bar).collect()
    }
}

pub fn look(color: api::BarColor, style: api::BarStyle) -> BarLook {
    BarLook {
        color: match color {
            api::BarColor::Pink => BarColor::Pink,
            api::BarColor::Blue => BarColor::Blue,
            api::BarColor::Red => BarColor::Red,
            api::BarColor::Green => BarColor::Green,
            api::BarColor::Yellow => BarColor::Yellow,
            api::BarColor::Purple => BarColor::Purple,
            api::BarColor::White => BarColor::White,
        },
        style: match style {
            api::BarStyle::Solid => BarStyle::Solid,
            api::BarStyle::Notches6 => BarStyle::Notches6,
            api::BarStyle::Notches10 => BarStyle::Notches10,
            api::BarStyle::Notches12 => BarStyle::Notches12,
            api::BarStyle::Notches20 => BarStyle::Notches20,
        },
    }
}

/// A new bar for `viewer`; a new bar has progress 0 (T5).
pub fn show(state: &RefCell<State>, host: &mut impl Host, viewer: PlayerId, uuid: Uuid, index: u8, bar: &api::Bar) {
    let id = host.bar_new(&bar.title, look(bar.color, bar.style));
    if bar.progress > 0.0 {
        host.bar_progress(id, bar.progress);
    }
    host.bar_add(id, uuid);
    if let Some(Some((_, old))) = with(state, host, |s| s.bars.handles.insert((viewer, index), (uuid, id))) {
        host.bar_drop(old);
    }
}

/// A change of a bar; nothing without a bar of exactly this player id.
pub fn set(
    state: &RefCell<State>,
    host: &mut impl Host,
    viewer: PlayerId,
    index: u8,
    title: Option<Text>,
    progress: Option<f32>,
    bar_look: Option<(api::BarColor, api::BarStyle)>,
) {
    let Some(Some((_, id))) = with(state, host, |s| s.bars.handles.get(&(viewer, index)).copied()) else { return };
    if let Some(title) = title {
        host.bar_title(id, &title);
    }
    if let Some(progress) = progress {
        host.bar_progress(id, progress);
    }
    if let Some((color, style)) = bar_look {
        host.bar_look(id, look(color, style));
    }
}

pub fn hide(state: &RefCell<State>, host: &mut impl Host, viewer: PlayerId, index: u8) {
    if let Some(Some((_, id))) = with(state, host, |s| s.bars.handles.remove(&(viewer, index))) {
        host.bar_drop(id);
    }
}

/// `uuid` joined or left: the bars of its earlier connections go.
pub fn drop_uuid(state: &RefCell<State>, host: &mut impl Host, uuid: Uuid) {
    for id in with(state, host, |s| s.bars.take_uuid(uuid)).unwrap_or_default() {
        host.bar_drop(id);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use pumbo_tabasco_core::api::{Bar, BarColor, BarStyle, Text};

    use super::*;
    use crate::driver::host::HostBase;
    use crate::driver::pump;
    use crate::driver::state::State;
    use crate::testing::FakeHost;

    fn bar(title: &str) -> Bar {
        Bar { title: Text::new(title).expect("a text"), progress: 0.5, color: BarColor::Red, style: BarStyle::Solid }
    }

    fn id(n: u32) -> PlayerId {
        let mut core = pumbo_tabasco_core::engine::Core::default();
        for i in 0..=n {
            core.event(pumbo_tabasco_core::api::PlayerEvent::Join(pumbo_tabasco_core::api::Player {
                uuid: Uuid(u128::from(i) + 100),
                name: format!("P{i}"),
                edition: pumbo_tabasco_core::api::Edition::Java,
                world: "minecraft:overworld".into(),
                game_mode: pumbo_tabasco_core::api::GameMode::Survival,
            }));
        }
        core.step(0, 0, true);
        core.roster().iter().map(|(id, _)| id).last().expect("a player")
    }

    #[test]
    fn bar_handles_of_a_uuid_are_dropped_at_join() {
        let state = RefCell::new(State::default());
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        let before = id(0);
        show(&state, &mut host, before, alfa, 0, &bar("Boss"));
        assert_eq!(host.client(alfa).bars.len(), 1);
        // The connection ends and comes back; the bar of the old one must go.
        host.leave(alfa);
        host.join("Alfa");
        let facts = host.players().into_iter().find(|p| p.uuid == alfa).expect("online");
        pump::joined(&state, &mut host, &facts);
        assert!(state.borrow().bars.is_empty());
        set(&state, &mut host, before, 0, Some(Text::new("New").expect("a text")), None, None);
        assert!(host.client(alfa).broken.is_empty(), "{:?}", host.client(alfa).broken);
        assert!(host.bar_players(BarId(1)).is_empty());
    }

    #[test]
    fn bar_set_without_a_handle_does_nothing() {
        let state = RefCell::new(State::default());
        let mut host = FakeHost::new();
        let alfa = host.join("Alfa");
        show(&state, &mut host, id(0), alfa, 0, &bar("Boss"));
        let sent = host.sent().len();
        // Another index, and the same index of another player id.
        set(&state, &mut host, id(0), 1, None, Some(1.0), None);
        set(&state, &mut host, id(1), 0, None, Some(1.0), None);
        hide(&state, &mut host, id(1), 0);
        assert_eq!(host.sent().len(), sent);
        set(&state, &mut host, id(0), 0, None, Some(1.0), None);
        assert_eq!(host.sent().len(), sent + 1);
    }
}

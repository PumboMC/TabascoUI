//! What modules say about objects on a client, and what a platform can show.

use super::player::{Edition, PlayerId};

pub use crate::view::object::{Bar, BarColor, BarStyle, Object, ObjectKey, Tag};

/// What the content of an object depends on. A module states content in the
/// widest scope in which it is one and never spreads it over viewers itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Scope {
    /// One content for everyone.
    Global,
    /// One content per player it is about, the same for every viewer.
    Target(PlayerId),
    /// One content per player who sees it.
    Viewer(PlayerId),
}

/// The kinds of things a client shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    HeaderFooter,
    TabName,
    TabOrder,
    Nametag,
    Sidebar,
    Bar,
    ActionBar,
    Chat,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::HeaderFooter,
        Kind::TabName,
        Kind::TabOrder,
        Kind::Nametag,
        Kind::Sidebar,
        Kind::Bar,
        Kind::ActionBar,
        Kind::Chat,
    ];
}

/// How a platform gets a thing of one kind to a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// Never: the core neither works it out for such a player nor asks for
    /// its values.
    Nobody,
    /// One call per player who sees it.
    Viewer,
    /// One call for the player it is about; the server sends it to every
    /// player in that world.
    TargetWorld,
    /// One call per viewer and player it is about, on the scoreboard of the
    /// viewer.
    EveryViewer,
}

/// What a platform shows to each edition, and how its server behaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caps {
    /// Per [`Kind`], in the order of [`Kind::ALL`].
    pub java: [Delivery; 8],
    pub bedrock: [Delivery; 8],
    /// The server loses the names in the player list on a world change (T7).
    pub tab_names_lost_on_world_change: bool,
    /// A player who changes world keeps the entries of the old one (T7).
    pub stale_entries_on_world_change: bool,
}

impl Caps {
    pub fn delivery(&self, edition: Edition, kind: Kind) -> Delivery {
        let table = match edition {
            Edition::Java => &self.java,
            Edition::Bedrock => &self.bedrock,
        };
        table.get(kind as usize).copied().unwrap_or(Delivery::Nobody)
    }
}

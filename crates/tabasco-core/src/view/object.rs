//! The objects a client holds, as modules state them.

use pumbo_text::NamedColor;

use crate::api::{Kind, Text};

/// Prefix, suffix and name color above the head of a player: a team on the
/// client.
#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub prefix: Text,
    pub suffix: Text,
    pub color: NamedColor,
}

/// Content a module puts on clients.
#[derive(Debug, Clone, PartialEq)]
pub enum Object {
    HeaderFooter {
        header: Text,
        footer: Text,
    },
    /// The name of the entry of a player in the player list.
    TabName(Text),
    /// Higher stands higher in the player list.
    TabOrder(i32),
    Nametag(Tag),
    /// Up to 15 lines.
    Scoreboard {
        title: Text,
        lines: Vec<Text>,
    },
    /// The line above the hotbar; an empty text is none.
    ActionBar(Text),
}

/// Which object, without its content; a module drops an object by its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ObjectKey {
    HeaderFooter,
    TabName,
    TabOrder,
    Nametag,
    Scoreboard,
    ActionBar,
}

impl Object {
    pub fn key(&self) -> ObjectKey {
        match self {
            Object::HeaderFooter { .. } => ObjectKey::HeaderFooter,
            Object::TabName(_) => ObjectKey::TabName,
            Object::TabOrder(_) => ObjectKey::TabOrder,
            Object::Nametag(_) => ObjectKey::Nametag,
            Object::Scoreboard { .. } => ObjectKey::Scoreboard,
            Object::ActionBar(_) => ObjectKey::ActionBar,
        }
    }
}

impl ObjectKey {
    pub fn kind(self) -> Kind {
        match self {
            ObjectKey::HeaderFooter => Kind::HeaderFooter,
            ObjectKey::TabName => Kind::TabName,
            ObjectKey::TabOrder => Kind::TabOrder,
            ObjectKey::Nametag => Kind::Nametag,
            ObjectKey::Scoreboard => Kind::Scoreboard,
            ObjectKey::ActionBar => Kind::ActionBar,
        }
    }
}

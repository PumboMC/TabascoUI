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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarColor {
    Pink,
    Blue,
    Red,
    Green,
    Yellow,
    Purple,
    White,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BarStyle {
    Solid,
    Notches6,
    Notches10,
    Notches12,
    Notches20,
}

/// A boss bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    pub title: Text,
    /// From 0 to 1.
    pub progress: f32,
    pub color: BarColor,
    pub style: BarStyle,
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
    Sidebar {
        title: Text,
        lines: Vec<Text>,
    },
    /// Bars show in the order of `index`, the order of the config.
    Bar {
        index: u8,
        bar: Bar,
    },
    ActionBar(Text),
}

/// Which object, without its content; a module drops an object by its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ObjectKey {
    HeaderFooter,
    TabName,
    TabOrder,
    Nametag,
    Sidebar,
    Bar(u8),
    ActionBar,
}

impl Object {
    pub fn key(&self) -> ObjectKey {
        match self {
            Object::HeaderFooter { .. } => ObjectKey::HeaderFooter,
            Object::TabName(_) => ObjectKey::TabName,
            Object::TabOrder(_) => ObjectKey::TabOrder,
            Object::Nametag(_) => ObjectKey::Nametag,
            Object::Sidebar { .. } => ObjectKey::Sidebar,
            Object::Bar { index, .. } => ObjectKey::Bar(*index),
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
            ObjectKey::Sidebar => Kind::Sidebar,
            ObjectKey::Bar(_) => Kind::Bar,
            ObjectKey::ActionBar => Kind::ActionBar,
        }
    }
}

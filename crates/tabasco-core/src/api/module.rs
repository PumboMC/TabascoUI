//! Modules: state machines on messages. A module says what clients should
//! show and in which scope its content is one; the view brings it to every
//! receiver. A module sees no other module, no server and nothing outside
//! `api`.

use std::fmt::Debug;

use serde_json::Value;

use super::config::Problem;
use super::player::{GameMode, Player, PlayerId};
use super::text::Text;
use super::view::{Kind, Object, ObjectKey, Scope};

/// A text a module watches, by a number the module picks.
pub type SlotId = u32;

/// Animations play at their own pace.
pub const PLAY: u64 = 0;
/// Every animation shows its rest text.
pub const STILL: u64 = u64::MAX;

/// `Send`: the state of the plugin lives in a `static` on Pumpkin 0.3.0.
pub trait Module: Debug + Send {
    /// The file of the module next to `config.toml` (`tablist.toml`); its tree
    /// comes in [`ModuleIn::Configure`].
    fn file(&self) -> Option<&'static str> {
        None
    }

    /// The JSON schema of the file: for the export document and for the
    /// comments of a file written by an import. `null` without a file.
    fn schema(&self) -> Value {
        Value::Null
    }

    /// The templates of a section, each with its key. The core compiles them
    /// and checks what they refer to before anything changes.
    fn templates(&self, _section: &Value) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Keys of [`Module::templates`] whose texts go to many players with
    /// every change (names in the player list, name tags): validation warns
    /// when one changes often.
    fn slow(&self, _key: &str) -> bool {
        false
    }

    /// Keys of [`Module::templates`] whose texts each player gets on his own,
    /// again with every new frame (header, footer, scoreboard, action bar):
    /// validation warns when an animation in one is faster than 250 ms.
    fn each_viewer(&self, _key: &str) -> bool {
        false
    }

    /// The `when` of a section, each with its key: the name of a condition
    /// of `conditions.toml` or expressions in one line, checked before
    /// anything changes.
    fn when(&self, _section: &Value) -> Vec<(String, String)> {
        Vec::new()
    }

    /// An animation faster than this, in milliseconds, shows its rest text
    /// in the text at `key` of [`Module::templates`]: [`PLAY`] for none,
    /// [`STILL`] for every one. The module watches the text the same way.
    fn still_below_ms(&self, _key: &str) -> u64 {
        PLAY
    }

    /// The kind of object a player may hide with `/ui toggle`. While he hides
    /// it, the core renders no watch of the module for him, asks none of its
    /// values for him, and his client shows none of it.
    fn toggle(&self) -> Option<Kind> {
        None
    }

    /// Permissions the module needs for every player while it runs: the
    /// core asks the server when a player joins and again after he writes in
    /// chat, never in between, and hands what he holds over with
    /// [`ModuleIn::Chat`].
    fn rights(&self) -> Vec<String> {
        Vec::new()
    }

    /// What is wrong in a section, apart from its templates; pure. A section
    /// without an error here never fails in [`ModuleIn::Configure`].
    fn check(&self, _section: &Value) -> Vec<Problem> {
        Vec::new()
    }

    fn handle(&mut self, message: &ModuleIn, out: &mut Vec<ModuleOut>);
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlayerChange {
    Joined { id: PlayerId, player: Player },
    Left(PlayerId),
    World { id: PlayerId, world: String },
    GameMode { id: PlayerId, game_mode: GameMode },
}

// A message lives for one hand-over, so the size of a text in it costs nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleIn {
    /// The section of the module from a candidate that passed every check;
    /// `null` when the module has no file or its feature is off. The core
    /// starts the new state empty, so a module states all its content again.
    Configure(Value),
    Player(PlayerChange),
    /// A watched template, rendered for `scope`.
    Rendered {
        slot: SlotId,
        scope: Scope,
        text: Text,
    },
    /// The first condition of a [`ModuleOut::Choose`] that holds for
    /// `scope`, `None` when none does.
    Chosen {
        slot: SlotId,
        scope: Scope,
        index: Option<usize>,
    },
    /// A player wrote `message` in chat; `rights` are the nodes of
    /// [`Module::rights`] the server last said he holds. A module that
    /// formats chat answers with [`ModuleOut::Deliver`]; without an answer
    /// the message is left to the server.
    Chat {
        from: PlayerId,
        message: String,
        rights: Vec<String>,
    },
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleOut {
    /// Render `template` for `scope`, with `args` in its slots (`{name}`); the
    /// text comes back as [`ModuleIn::Rendered`], again whenever a value in it
    /// changes. A `quiet` watch writes no line about a placeholder nobody
    /// answers (a value that orders the list, not one that is shown). An
    /// animation faster than `still_below_ms` shows its rest text and asks
    /// for no render with its frames.
    Watch {
        slot: SlotId,
        template: String,
        scope: Scope,
        args: Vec<(String, String)>,
        quiet: bool,
        still_below_ms: u64,
    },
    /// Choose a variant by `when`: names of conditions or expressions in
    /// one line, top first; an empty one always holds. The answer comes as
    /// [`ModuleIn::Chosen`], per player when a condition depends on one, as
    /// soon as the values it needs have answers and again whenever one of
    /// them changes. [`ModuleOut::Unwatch`] ends it.
    Choose {
        slot: SlotId,
        when: Vec<String>,
        scope: Scope,
    },
    Unwatch {
        slot: SlotId,
        scope: Scope,
    },
    /// Content in the widest scope in which it is one.
    Put {
        object: Object,
        scope: Scope,
    },
    Drop {
        key: ObjectKey,
        scope: Scope,
    },
    /// The line of a chat message for every receiver, and the own line of
    /// some of them (a mention). It goes to the receivers at once, past the
    /// view.
    Deliver {
        line: Text,
        highlight_for: Vec<(PlayerId, Text)>,
    },
}

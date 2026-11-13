//! Operations: what the driver does on the server so that a client holds what
//! the view wants. Each one says what to do (create or update, a new line or
//! a changed one), so the driver never guesses what the server has.

use crate::api::{PlayerId, Tag, Text};

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    HeaderFooter {
        viewer: PlayerId,
        header: Text,
        footer: Text,
    },
    /// The name of the entry of `target`, for every player in its world;
    /// `None` gives the plain name back.
    TabName {
        target: PlayerId,
        name: Option<Text>,
    },
    TabOrder {
        target: PlayerId,
        order: i32,
    },
    /// A team on the scoreboard of `viewer`, with its members.
    TeamCreate {
        viewer: PlayerId,
        team: String,
        tag: Tag,
        members: Vec<String>,
    },
    /// New texts for a team the client has, and its members again: the server
    /// forgets them on an update (T1). There is no operation that takes a
    /// member out of a team: a member moves by joining another one.
    TeamUpdate {
        viewer: PlayerId,
        team: String,
        tag: Tag,
        members: Vec<String>,
    },
    /// The whole team goes; its members are in no team then.
    TeamDrop {
        viewer: PlayerId,
        team: String,
    },
    ScoreboardOpen {
        viewer: PlayerId,
        objective: String,
        title: Text,
    },
    ScoreboardTitle {
        viewer: PlayerId,
        objective: String,
        title: Text,
    },
    /// Line `line`, 0 at the top; `new` when the client does not have it yet.
    ScoreboardLine {
        viewer: PlayerId,
        objective: String,
        line: u8,
        text: Text,
        new: bool,
    },
    /// The lines from `keep` up to `had` go.
    ScoreboardResize {
        viewer: PlayerId,
        objective: String,
        keep: u8,
        had: u8,
    },
    /// The objective and its `lines` lines go.
    ScoreboardClose {
        viewer: PlayerId,
        objective: String,
        lines: u8,
    },
    ActionBar {
        viewer: PlayerId,
        text: Text,
    },
    Message {
        viewer: PlayerId,
        text: Text,
    },
}

impl Op {
    /// Kinds of operations, one per variant.
    pub const KINDS: usize = 13;

    /// The number of the kind of the operation, for the cost learnt for it.
    pub fn kind(&self) -> usize {
        match self {
            Op::HeaderFooter { .. } => 0,
            Op::TabName { .. } => 1,
            Op::TabOrder { .. } => 2,
            Op::TeamCreate { .. } => 3,
            Op::TeamUpdate { .. } => 4,
            Op::TeamDrop { .. } => 5,
            Op::ScoreboardOpen { .. } => 6,
            Op::ScoreboardTitle { .. } => 7,
            Op::ScoreboardLine { .. } => 8,
            Op::ScoreboardResize { .. } => 9,
            Op::ScoreboardClose { .. } => 10,
            Op::ActionBar { .. } => 11,
            Op::Message { .. } => 12,
        }
    }
}

#[cfg(test)]
mod tests {
    use pumbo_text::NamedColor;

    use super::*;
    use crate::api::{PlayerId, Tag, Text};

    /// The team members an operation takes off the client. The match has no
    /// wildcard: a new operation has to answer for itself here.
    fn removed_members(op: &Op) -> Vec<String> {
        match op {
            // A member moves by joining another team, and the client moves it
            // without a word; an update sends the members again.
            Op::TeamCreate { .. } | Op::TeamUpdate { .. } => Vec::new(),
            // A whole team goes and its members are in no team: nothing a
            // client can refuse (T2).
            Op::TeamDrop { .. } | Op::ScoreboardResize { .. } | Op::ScoreboardClose { .. } => Vec::new(),
            Op::HeaderFooter { .. }
            | Op::TabName { .. }
            | Op::TabOrder { .. }
            | Op::ScoreboardOpen { .. }
            | Op::ScoreboardTitle { .. }
            | Op::ScoreboardLine { .. }
            | Op::ActionBar { .. }
            | Op::Message { .. } => Vec::new(),
        }
    }

    #[test]
    fn no_operation_removes_a_team_member() {
        let id = PlayerId::new(0, 1);
        let text = Text::new("x").expect("a text");
        let tag = Tag { prefix: text.clone(), suffix: text.clone(), color: NamedColor::White };
        let objective = String::from("tb_sb");
        let members = vec![String::from("Alfa")];
        let every = [
            Op::HeaderFooter { viewer: id, header: text.clone(), footer: text.clone() },
            Op::TabName { target: id, name: Some(text.clone()) },
            Op::TabOrder { target: id, order: 1 },
            Op::TeamCreate { viewer: id, team: "tb_nalfa".into(), tag: tag.clone(), members: members.clone() },
            Op::TeamUpdate { viewer: id, team: "tb_nalfa".into(), tag, members },
            Op::TeamDrop { viewer: id, team: "tb_nalfa".into() },
            Op::ScoreboardOpen { viewer: id, objective: objective.clone(), title: text.clone() },
            Op::ScoreboardTitle { viewer: id, objective: objective.clone(), title: text.clone() },
            Op::ScoreboardLine { viewer: id, objective: objective.clone(), line: 0, text: text.clone(), new: true },
            Op::ScoreboardResize { viewer: id, objective: objective.clone(), keep: 1, had: 2 },
            Op::ScoreboardClose { viewer: id, objective, lines: 1 },
            Op::ActionBar { viewer: id, text: text.clone() },
            Op::Message { viewer: id, text },
        ];
        for op in &every {
            assert_eq!(removed_members(op), Vec::<String>::new(), "{op:?}");
        }
    }
}

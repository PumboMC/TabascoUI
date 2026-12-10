//! An actor for admins and other plugins next to the scoreboard: the entry of
//! a scoreboard line (`§0`, `§1`, …) joins or leaves a team of theirs, on the board
//! of a world (`/team` in the console) or on the board of a player (another
//! plugin), while lines change.

use super::Stack;
use super::teams::Owner;

impl Stack {
    /// The entry of line `line` joins (`true`) or leaves the team of `owner`.
    pub fn line_entry(&mut self, owner: Owner, line: u8, join: bool) {
        let Some(board) = self.board_of(owner) else { return };
        let entry = format!("§{line:x}");
        if join {
            self.join_team(&board, &entry);
        } else {
            self.leave_team(&board, &entry);
        }
    }
}

//! A configuration as the core and modules see it: the texts of all files,
//! the strict reading of a section, and the problems found in them.

pub use crate::config::candidate::Candidate;
pub use crate::config::read::{Problem, Read, read_tree};
pub use crate::config::schema::schema_of;

/// What a commit applied.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Summary {
    /// Warnings of the files: they did not stop the commit.
    pub warnings: Vec<Problem>,
}

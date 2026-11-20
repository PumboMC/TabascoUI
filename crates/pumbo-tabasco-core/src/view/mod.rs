//! The view: what every client should hold, and the operations that get it
//! there.

pub mod audience;
mod caps;
pub mod diff;
mod dirty;
pub mod mirror;
pub mod object;
pub mod op;
pub mod switch;
pub mod teams;

pub use op::Op;

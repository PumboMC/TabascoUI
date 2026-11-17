//! The view: what every client should hold, and the operations that get it
//! there.

pub mod audience;
mod caps;
pub mod diff;
pub mod mirror;
pub mod object;
pub mod op;
pub mod teams;

pub use op::Op;

//! What the core wants done next.

use crate::view::Op;

/// The answer of [`crate::engine::Core::step`]. Each variant arrives together
/// with its handling in the driver.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Nothing to do in this run.
    Idle,
    /// Operations for the server, in this order.
    Apply(Vec<Op>),
}

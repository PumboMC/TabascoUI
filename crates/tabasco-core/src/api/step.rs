//! What the core wants done next.

use super::values::ValueRequest;
use crate::view::Op;

/// The answer of [`crate::engine::Core::step`]. Each variant arrives together
/// with its handling in the driver.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Nothing to do in this run.
    Idle,
    /// Operations for the server, in this order; none after a step that
    /// made renders, or while renders wait for the next one.
    Apply(Vec<Op>),
    /// Values to ask; the answers go to [`crate::engine::Core::values`] with `ticket`.
    Fetch { ticket: u32, requests: Vec<ValueRequest> },
}

//! What the core wants done next.

/// The answer of [`crate::engine::Core::step`]. Each variant arrives together
/// with its handling in the driver.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Nothing to do in this run.
    Idle,
}

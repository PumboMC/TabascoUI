//! Test doubles of the server: a model of a vanilla client and a fake host
//! with the measured bugs of Pumpkin 0.3.0. Built for the tests of this crate
//! and, with the feature `testing`, for `tests/`.

pub mod client_model;
pub mod fake_boards;
pub mod fake_events;
pub mod fake_host;
pub mod fake_perms;
pub mod fake_pie;
pub mod fake_stall;
pub mod fake_tab;
pub mod probe_module;
pub mod scenario;

pub use fake_host::FakeHost;

/// Runs a call of the driver to its end. The fake host answers every call at
/// once, so the future is ready at its first poll.
pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(out) = future.as_mut().poll(&mut context) {
            return out;
        }
    }
}

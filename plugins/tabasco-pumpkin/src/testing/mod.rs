//! Test doubles of the server: a model of a vanilla client and a fake host
//! with the measured bugs of Pumpkin 0.2.x. Built for the tests of this crate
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

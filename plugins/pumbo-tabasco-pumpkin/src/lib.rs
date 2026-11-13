//! PumboTabasco for Pumpkin.
//!
//! The rules live in `pumbo-tabasco-core`. This crate connects them to the
//! Pumpkin plugin API: [`wit`] is the WebAssembly binding and only exists in
//! the plugin file.

pub mod driver;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
#[cfg(target_arch = "wasm32")]
mod wit;

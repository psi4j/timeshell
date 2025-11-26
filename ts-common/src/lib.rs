//! Shared types and IPC protocol for timeshell.
//!
//! This crate defines the shared memory structure and time calculation
//! logic used by both the CLI and the preload library.

mod state;
mod time;

pub use state::{TimeState, MAGIC_BYTES, STATE_VERSION};
pub use time::{calculate_fake_time, TimeSpec};

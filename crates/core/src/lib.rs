//! Platform-independent heart of the clicker.
//!
//! Nothing in this crate talks to an operating system: the engine drives the
//! traits in [`platform`], which `clicker-platform` implements for Windows,
//! macOS and Linux, and which the tests implement with a virtual clock.

pub mod cadence;
pub mod dates;
pub mod engine;
pub mod failsafe;
pub mod hotkey;
pub mod keys;
pub mod plan;
pub mod platform;
pub mod presets;
pub mod rng;
pub mod settings;
pub mod stats;
pub mod stop;

pub use settings::Settings;
pub use stop::StopReason;

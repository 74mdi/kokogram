//! The few things that differ between Windows, macOS and Linux: where config lives, starting with the
//! computer, and desktop notifications. No dependencies: each one is a file write or a call to a tool
//! the OS already ships.

pub mod autostart;
pub mod display;
pub mod notify;
pub mod open;
pub mod paths;

//! State-driven human interaction channels.
#[cfg(target_os = "macos")]
pub mod notifications;
mod retry;
pub mod telegram;
#[cfg(target_os = "macos")]
pub mod window;

#[cfg(target_os = "macos")]
pub(crate) mod swiftui;

pub(crate) mod settings;

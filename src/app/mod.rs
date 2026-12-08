//! Application commands, shared logic and process utilities.
#[cfg(target_os = "macos")]
pub(crate) mod actor_system;
pub(crate) mod cli;
pub(crate) mod codex_bridge;
pub(crate) mod core;
pub(crate) mod git;
pub(crate) mod ipc;
pub(crate) mod process;
pub(crate) mod setup;
pub(crate) mod tools;

pub(crate) mod ids;
#[cfg(test)]
mod tests;

pub(crate) mod pull_requests;

pub(crate) mod repositories;

pub(crate) mod repository_inventory;

pub(crate) mod repository_local;

pub(crate) mod worktree_operations;

pub(crate) mod repository_prs;

pub(crate) mod session_scripts;

pub(crate) mod script_runner;

pub(crate) mod make_launchers;

pub(crate) mod local_git;
pub(crate) mod github_auth;

pub(crate) mod local_diff;

pub(crate) mod linear;

pub(crate) mod source_files;

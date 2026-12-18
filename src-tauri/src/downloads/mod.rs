//! Downloads: a list of files being fetched, with pause and resume, naming masks and rules, batch
//! addresses, page sniffing and local PDF tools.
//!
//! Everything here runs in Rust and starts from the shell, on the user's tap: a page can only be
//! read (`sniff`), never made to start a download, and it never sees the list or local file tools.

mod media_candidate {
    pub const SCRIPT: &str = include_str!("media_candidate.js");
}
mod commands;
mod kind;
mod manager;
mod model;
mod naming;
mod pattern;
pub mod pdf_tools;
mod settings;
mod sniff;
mod thumbnail;
mod transfer;

pub use commands::*;
pub use manager::Manager;
pub use model::Status;

#[cfg(test)]
mod tests;

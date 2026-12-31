//! Puts the plan limits ai-usagebar knows on the bar of the Smooth shell.
//!
//! Smooth reads limits from files named under `[ai] sources` in its settings and looks again when
//! one changes. So this collects a report, rewrites it in that format and saves it. Nothing of
//! Smooth is patched, linked or injected.

pub mod agent;
pub mod config;
pub mod convert;
pub mod install;
pub mod output;
pub mod paths;
pub mod smooth;
pub mod source;

pub type Result<T> = std::result::Result<T, String>;

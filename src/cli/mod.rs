//! CLI module: command-line interface definitions, completion, and cache.

/// CLI argument definitions.
pub mod interface;
/// Shell completion script generation and completers.
pub mod completion;

pub use interface::{CacheAction, Cli, Commands, ListResource, ShowResource};

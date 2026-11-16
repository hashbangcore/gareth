//! Core types and services used by the CLI.
mod config;
/// CLI argument definitions.
pub mod interface;
mod providers;
mod router;
/// Trace server for raw LLM traffic.
pub mod trace;

pub use interface::{Cli, Commands};
pub use providers::{ProviderCatalog, ProviderSettings};
pub use router::{Message, Service, Tool, ToolCall, Turn, describe};

pub fn read_config_file(config_path: Option<&str>) -> Result<String, std::io::Error> {
    std::fs::read_to_string(crate::util::config::path(config_path))
}

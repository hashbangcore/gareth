//! Work with the tools of an MCP server.

pub mod access;
mod client;
pub(crate) mod config;
mod protocol;

pub use access::{Options, dispatch, list_servers, server_names, show_tools};

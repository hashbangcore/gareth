//! Operations: MCP, pipeline, and skills.

/// Works with the tools of an MCP server.
pub mod mcp;
/// Sends a single prompt to the model.
pub mod pipeline;
/// Loads named system instructions from the configured skills directory.
pub mod skills;

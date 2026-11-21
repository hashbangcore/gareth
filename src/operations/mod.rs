//! Operations: MCP, pipeline, scripts, and skills.

/// Works with the tools of an MCP server.
pub mod mcp;
/// Sends a single prompt to the model.
pub mod pipeline;
/// Executes local agent scripts from `.agents/scripts`.
pub mod scripts;
/// Loads named system instructions from the configured skills directory.
pub mod skills;

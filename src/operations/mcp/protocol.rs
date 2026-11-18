//! MCP data Gareth passes to its agent layer.

use serde::Deserialize;

/// What the server says about itself.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct ServerInfo {
    /// The name of the server.
    #[serde(default)]
    pub name: String,
    /// The version of the server.
    #[serde(default)]
    pub version: String,
}

/// The answer of the initialize method.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Initialize {
    /// The version of the protocol the server speaks.
    #[serde(default)]
    pub protocol_version: String,
    /// What the server says about itself.
    #[serde(default)]
    pub server_info: ServerInfo,
    /// The instructions the server gives to the client.
    #[serde(default)]
    pub instructions: Option<String>,
}

/// A tool the server offers.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    /// The name of the tool.
    pub name: String,
    /// What the tool does.
    #[serde(default)]
    pub description: String,
    /// The schema of the arguments.
    #[serde(default)]
    pub input_schema: Option<serde_json::Value>,
}

impl Tool {
    /// Returns the schema of the arguments, always an object schema.
    pub fn parameters(&self) -> serde_json::Value {
        let Some(schema) = &self.input_schema else {
            return serde_json::json!({ "type": "object", "properties": {} });
        };

        if !schema.is_object() {
            return serde_json::json!({ "type": "object", "properties": {} });
        }

        let mut schema = schema.clone();
        if schema.get("type").is_none() {
            schema["type"] = serde_json::json!("object");
        }
        schema
    }
}

#[cfg(test)]
#[path = "./testing/protocol/mod.rs"]
mod tests;

use super::*;

#[test]
fn reads_the_answer_of_the_server() {
    let answer: Initialize = serde_json::from_value(serde_json::json!({
        "protocolVersion": "2025-06-18",
        "serverInfo": { "name": "fake", "version": "1.0" },
        "instructions": "use the tools"
    }))
    .unwrap();

    assert_eq!(answer.protocol_version, "2025-06-18");
    assert_eq!(answer.server_info.name, "fake");
    assert_eq!(answer.server_info.version, "1.0");
    assert_eq!(answer.instructions.as_deref(), Some("use the tools"));
}

#[test]
fn reads_an_answer_that_leaves_the_optional_parts_out() {
    let answer: Initialize = serde_json::from_value(serde_json::json!({})).unwrap();

    assert_eq!(answer.protocol_version, "");
    assert_eq!(answer.server_info.name, "");
    assert!(answer.instructions.is_none());
}

#[test]
fn gives_a_tool_without_a_schema_an_empty_object_schema() {
    let tool: Tool = serde_json::from_value(serde_json::json!({ "name": "nix" })).unwrap();

    let parameters = tool.parameters();

    assert_eq!(parameters["type"], "object");
    assert!(parameters["properties"].as_object().unwrap().is_empty());
}

#[test]
fn keeps_the_schema_of_a_tool() {
    let tool: Tool = serde_json::from_value(serde_json::json!({
        "name": "nix",
        "inputSchema": { "type": "object", "properties": { "action": {} } }
    }))
    .unwrap();

    let parameters = tool.parameters();

    assert_eq!(parameters["type"], "object");
    assert!(parameters["properties"].get("action").is_some());
}

#[test]
fn makes_a_schema_without_a_type_an_object_schema() {
    let tool: Tool = serde_json::from_value(serde_json::json!({
        "name": "nix",
        "inputSchema": { "properties": {} }
    }))
    .unwrap();

    assert_eq!(tool.parameters()["type"], "object");
}

use super::*;

fn tool_call(id: &str, name: &str) -> core::ToolCall {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "type": "function",
        "function": { "name": name, "arguments": "{}" }
    }))
    .unwrap()
}

#[test]
fn appends_all_tool_results_before_a_follow_up() {
    let calls = vec![tool_call("call-1", "search"), tool_call("call-2", "list")];
    let mut messages = vec![core::Message::assistant(calls.clone())];
    let results = vec![
        (calls[0].clone(), "first result".to_string()),
        (calls[1].clone(), "second result".to_string()),
    ];

    append_tool_results(&mut messages, &results, Some("continue"));

    assert_eq!(
        messages
            .iter()
            .map(|message| message.role.label())
            .collect::<Vec<_>>(),
        ["ASSISTANT", "TOOL", "TOOL", "USER"]
    );
    assert_eq!(messages[1].tool_call_id.as_deref(), Some("call-1"));
    assert_eq!(messages[2].tool_call_id.as_deref(), Some("call-2"));
}

#[test]
fn includes_stdin_with_the_command_line_question() {
    let prompt = vec!["how".to_string(), "is it".to_string()];
    let question = question(&prompt, "attached text");

    assert!(question.starts_with("how is it"));
    assert!(question.contains("attached text"));
}

#[test]
fn takes_the_question_from_the_input() {
    assert_eq!(question(&[], "  a question\n"), "a question");
}

#[test]
fn keeps_the_instructions_of_the_server() {
    let text = system_message("use the tools", None);
    assert_eq!(text.as_deref(), Some("use the tools"));
}

#[test]
fn leaves_out_the_instructions_when_there_are_none() {
    let text = system_message("   ", None);
    assert_eq!(text, None);
}

#[test]
fn keeps_skill_content_without_wrapping_it() {
    let text = system_message("", Some("  Follow the documentation style.  "));
    assert_eq!(text.as_deref(), Some("Follow the documentation style."));
}

#[test]
fn joins_server_and_skill_instructions() {
    let text = system_message("Use the music server.", Some("Keep answers concise."));
    assert_eq!(
        text.as_deref(),
        Some("Use the music server.\n\nKeep answers concise.")
    );
}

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
fn takes_the_question_from_the_command_line() {
    let prompt = vec!["how".to_string(), "is it".to_string()];
    assert_eq!(question(&prompt, "ignored"), "how is it");
}

#[test]
fn takes_the_question_from_the_input() {
    assert_eq!(question(&[], "  a question\n"), "a question");
}

#[test]
fn keeps_the_instructions_of_the_server() {
    let text = system_message("use the tools", "nixos", None);
    assert!(text.contains("nixos server"));
    assert!(text.contains("use the tools"));
}

#[test]
fn leaves_out_the_instructions_when_there_are_none() {
    let text = system_message("   ", "nixos", None);
    assert!(text.contains("nixos server"));
    assert!(!text.contains("   \n\n"));
}

#[test]
fn adds_skill_content_as_a_system_instruction_block() {
    let text = system_message("", "filesystem", Some("Follow the documentation style."));

    assert!(text.contains(
        ":: SYSTEM INSTRUCTION ::\nFollow the documentation style.\n:: END SYSTEM INSTRUCTION ::"
    ));
}

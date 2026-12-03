use super::build_messages;

#[test]
fn sends_the_request_as_user_content() {
    let messages = build_messages("a question", "", None);
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].role.label(), "USER");
    assert_eq!(messages[0].content, "a question");
    assert!(!messages[0].content.contains("ATTACHED FILES"));
}

#[test]
fn attaches_the_stdin() {
    let messages = build_messages("a question", "content\n", None);
    assert!(messages[0].content.contains(":: ATTACHED FILES ::"));
    assert!(messages[0].content.contains("content"));
}

#[test]
fn adds_a_skill_before_the_user_prompt() {
    let messages = build_messages("a question", "", Some("Keep docs concise."));

    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].role.label(), "SYSTEM");
    assert_eq!(messages[0].content, "Keep docs concise.");
    assert_eq!(messages[1].role.label(), "USER");
    assert_eq!(messages[1].content, "a question");
}

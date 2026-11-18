use super::build_prompt;

#[test]
fn wraps_the_request_in_the_user_hint_block() {
    let prompt = build_prompt("a question", "", None);
    assert!(prompt.contains(":: USER HINT ::\na question\n:: END USER HINT ::"));
    assert!(!prompt.contains("ATTACHED FILES"));
}

#[test]
fn attaches_the_stdin() {
    let prompt = build_prompt("a question", "content\n", None);
    assert!(prompt.contains(":: ATTACHED FILES ::"));
    assert!(prompt.contains("content"));
}

#[test]
fn adds_a_skill_before_the_user_prompt() {
    let prompt = build_prompt("a question", "", Some("Keep docs concise."));

    assert!(prompt.starts_with(
        ":: SYSTEM INSTRUCTION ::\nKeep docs concise.\n:: END SYSTEM INSTRUCTION ::\n\n"
    ));
    assert!(prompt.contains(":: USER HINT ::\na question\n:: END USER HINT ::"));
}

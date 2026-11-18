use super::*;

#[test]
fn piped_output_is_not_rendered() {
    assert_eq!(render_markdown_auto("**crudo**", false), "**crudo**");
    assert!(!render_markdown_auto("**crudo**", true).contains("**"));
}

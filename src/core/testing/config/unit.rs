use super::*;

#[test]
fn lists_both_variables_when_nothing_is_set() {
    assert_eq!(missing_vars(None, None), vec!["GARETH_URL", "GARETH_MODEL"]);
}

#[test]
fn lists_only_the_missing_one() {
    assert_eq!(
        missing_vars(Some("http://x/v1"), None),
        vec!["GARETH_MODEL"]
    );
    assert_eq!(missing_vars(None, Some("model")), vec!["GARETH_URL"]);
}

#[test]
fn lists_nothing_when_both_are_set() {
    assert!(missing_vars(Some("http://x/v1"), Some("model")).is_empty());
}

#[test]
fn names_every_missing_variable_in_one_message() {
    assert_eq!(
        missing_message(&missing_vars(None, None)),
        "missing GARETH_URL and GARETH_MODEL"
    );
    assert_eq!(
        missing_message(&missing_vars(Some("http://x/v1"), None)),
        "missing GARETH_MODEL"
    );
}

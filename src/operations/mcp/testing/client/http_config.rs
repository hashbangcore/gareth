use super::*;

#[test]
fn leaves_literal_http_header_values_unchanged() {
    assert_eq!(
        resolve_header_value("application/json").unwrap(),
        "application/json"
    );
    assert_eq!(
        resolve_header_value("Bearer ${TOKEN}").unwrap(),
        "Bearer ${TOKEN}"
    );
}

#[test]
fn expands_http_header_env_expressions_with_literal_prefixes() {
    let path = std::env::var("PATH").expect("test environment provides PATH");
    assert_eq!(
        resolve_header_value("Bearer env(PATH)").unwrap(),
        format!("Bearer {path}")
    );
}

#[test]
fn expands_http_header_shell_expressions_with_literal_prefixes() {
    assert_eq!(
        resolve_header_value("Bearer sh(printf 'secret-token\\n')").unwrap(),
        "Bearer secret-token"
    );
}

#[test]
fn validates_http_header_names_and_values_before_connecting() {
    let invalid_name = [("not a header".to_string(), "value".to_string())]
        .into_iter()
        .collect();
    assert!(parse_http_headers(&invalid_name).is_err());

    let invalid_value = [("x-token".to_string(), "line\nbreak".to_string())]
        .into_iter()
        .collect();
    assert!(parse_http_headers(&invalid_value).is_err());
}

#[test]
fn reports_missing_http_header_environment_variables_without_leaking_values() {
    let result = resolve_header_value("Bearer env(GARETH_TEST_MISSING_MCP_TOKEN_83F1)");
    let error = result.unwrap_err().to_string();
    assert!(error.contains("GARETH_TEST_MISSING_MCP_TOKEN_83F1"));
    assert!(!error.contains("Bearer"));
}

#[test]
fn rejects_malformed_http_header_credential_expressions() {
    assert!(resolve_header_value("Bearer env(TOKEN").is_err());
    assert!(resolve_header_value("Bearer env()").is_err());
}

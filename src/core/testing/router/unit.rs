use super::*;

#[test]
fn appends_chat_completions_to_the_api_base_url() {
    assert_eq!(
        chat_completions_endpoint("https://example.ai/v1").unwrap(),
        "https://example.ai/v1/chat/completions"
    );
}

#[test]
fn appends_chat_completions_after_a_trailing_slash_and_keeps_query_parameters() {
    assert_eq!(
        chat_completions_endpoint("https://provider.test/api/v1/?key=value").unwrap(),
        "https://provider.test/api/v1/chat/completions?key=value"
    );
}

/// A completion body as an OpenAI-compatible server would return it.
const OK_BODY: &str = r#"{"id":"chatcmpl-1","object":"chat.completion","created":1,"model":"qwen2.5:0.5b","choices":[{"index":0,"message":{"role":"assistant","content":"Hello, my name is Qwen"},"finish_reason":"stop"}],"usage":{"prompt_tokens":36,"completion_tokens":20,"total_tokens":56}}"#;

/// A completion body where the model asks for a tool.
const TOOL_BODY: &str = r#"{"choices":[{"index":0,"message":{"role":"assistant","content":"","tool_calls":[{"id":"call-1","type":"function","function":{"name":"get_weather","arguments":"{\"city\": \"Madrid\"}"}}]},"finish_reason":"tool_calls"}]}"#;

#[test]
fn reads_a_turn_that_asks_for_a_tool() {
    let turn = parse_turn(StatusCode::OK, TOOL_BODY).unwrap();

    match turn {
        Turn::ToolCalls(calls) => {
            assert_eq!(calls.len(), 1);
            assert_eq!(calls[0].function.name, "get_weather");
            assert_eq!(calls[0].id, "call-1");
        }
        other => panic!("expected tool calls, got {other:?}"),
    }
}

#[test]
fn reads_a_turn_that_answers_with_a_text() {
    let turn = parse_turn(StatusCode::OK, OK_BODY).unwrap();

    match turn {
        Turn::Text(text) => assert_eq!(text, "Hello, my name is Qwen"),
        other => panic!("expected a text, got {other:?}"),
    }
}

#[test]
fn reports_a_turn_without_content_and_without_calls() {
    let body = r#"{"choices":[{"index":0,"message":{"role":"assistant","content":"  "}}]}"#;

    let err = parse_turn(StatusCode::OK, body).unwrap_err();

    assert!(matches!(err, ServiceError::EmptyContent));
}

#[test]
fn reports_a_turn_that_the_endpoint_refuses() {
    let body = r#"{"error":{"message":"model not found"}}"#;

    let err = parse_turn(StatusCode::NOT_FOUND, body).unwrap_err();

    assert!(err.to_string().contains("model not found"));
}

#[test]
fn writes_the_role_of_every_message() {
    let messages = vec![
        Message::system("rules"),
        Message::user("question"),
        Message::assistant(vec![]),
    ];

    let value = serde_json::to_value(&messages).unwrap();

    assert_eq!(value[0]["role"], "system");
    assert_eq!(value[1]["role"], "user");
    assert_eq!(value[2]["role"], "assistant");
}

#[test]
fn writes_the_name_of_a_tool_message() {
    let call = ToolCall {
        id: "call-1".to_string(),
        kind: CallKind::Function,
        function: ToolFunction {
            name: "get_weather".to_string(),
            arguments: "{}".to_string(),
        },
    };

    let value = serde_json::to_value(Message::tool(&call, "20 degrees")).unwrap();

    assert_eq!(value["role"], "tool");
    assert_eq!(value["name"], "get_weather");
    assert_eq!(value["tool_call_id"], "call-1");
}

#[test]
fn writes_the_kind_of_a_tool_call() {
    let value = serde_json::to_value(ToolCall {
        id: "call-1".to_string(),
        kind: CallKind::Function,
        function: ToolFunction {
            name: "get_weather".to_string(),
            arguments: "{}".to_string(),
        },
    })
    .unwrap();

    assert_eq!(value["type"], "function");
}

#[test]
fn reads_the_arguments_of_a_call() {
    let call = ToolCall {
        id: "call-1".to_string(),
        kind: CallKind::Function,
        function: ToolFunction {
            name: "get_weather".to_string(),
            arguments: "{\"city\": \"Madrid\"}".to_string(),
        },
    };

    assert_eq!(call.arguments()["city"], "Madrid");
}

#[test]
fn reads_no_arguments_when_they_are_not_json() {
    let call = ToolCall {
        id: "call-1".to_string(),
        kind: CallKind::Function,
        function: ToolFunction {
            name: "get_weather".to_string(),
            arguments: "Madrid".to_string(),
        },
    };

    assert!(call.arguments().as_object().unwrap().is_empty());
}

#[test]
fn describes_the_conversation_and_the_tools() {
    let tools = vec![Tool {
        name: "nix".to_string(),
        description: "Query NixOS".to_string(),
        parameters: serde_json::json!({ "type": "object" }),
    }];

    let text = describe(&[Message::user("question")], &tools);

    assert!(text.contains(":: TOOL ::\nnix\nQuery NixOS"));
    assert!(text.contains(":: USER ::\nquestion"));
}

#[test]
fn reads_the_assistant_content_from_a_completion() {
    let content = parse_completion(OK_BODY).unwrap();
    assert_eq!(content, "Hello, my name is Qwen");
}

#[test]
fn reports_a_completion_without_choices() {
    assert!(matches!(
        parse_completion(r#"{"choices":[]}"#),
        Err(ServiceError::NoChoices)
    ));
}

#[test]
fn reports_empty_content() {
    let err = parse_completion(r#"{"choices":[{"message":{"content":"   "}}]}"#).unwrap_err();
    assert!(matches!(err, ServiceError::EmptyContent));
    assert_eq!(err.to_string(), "the model returned an empty response");
}

#[test]
fn reports_unparseable_bodies_with_a_snippet() {
    let err = parse_completion("{\"choices\":[{\"mess").unwrap_err();
    assert!(matches!(err, ServiceError::UnexpectedBody { .. }));
    assert!(err.to_string().contains("{\"choices\":[{\"mess"));

    // A native Ollama reply is valid JSON but not a chat completion.
    let native = parse_completion(r#"{"model":"qwen2.5:0.5b","done":true}"#).unwrap_err();
    assert!(native.to_string().contains("missing field `choices`"));
    assert!(native.to_string().contains("qwen2.5:0.5b"));
}

#[test]
fn accepts_a_successful_response() {
    assert_eq!(
        parse_response(StatusCode::OK, OK_BODY).unwrap(),
        "Hello, my name is Qwen"
    );
}

#[test]
fn surfaces_the_message_the_endpoint_reports() {
    let body = r#"{"error":{"message":"minimax-m2.5 was retired at 2026-07-31 00:00:00 -0700 PDT (ref: 1a338720)","type":"api_error","param":null,"code":null}}"#;
    let err = parse_response(StatusCode::GONE, body).unwrap_err();

    let shown = err.to_string();
    assert!(shown.starts_with("410 Gone: "), "shown was {shown:?}");
    assert!(
        shown.contains("minimax-m2.5 was retired at 2026-07-31"),
        "shown was {shown:?}"
    );
    assert!(shown.contains("1a338720"));
}

#[test]
fn falls_back_to_the_body_when_the_endpoint_explains_nothing() {
    let err = parse_response(
        StatusCode::INTERNAL_SERVER_ERROR,
        "<html><body>502 Bad Gateway</body></html>",
    )
    .unwrap_err();

    let shown = err.to_string();
    assert!(
        shown.starts_with("500 Internal Server Error: "),
        "{shown:?}"
    );
    assert!(shown.contains("502 Bad Gateway"));
}

#[test]
fn reads_error_messages_in_every_shape() {
    assert_eq!(
        error_message(r#"{"error":{"message":"model not found"}}"#).as_deref(),
        Some("model not found")
    );
    assert_eq!(
        error_message(r#"{"error":{"code":"x","message":"bad key"}}"#).as_deref(),
        Some("bad key")
    );
    assert_eq!(
        error_message(r#"{"error":"model not found"}"#).as_deref(),
        Some("model not found")
    );
    assert_eq!(
        error_message(r#"{"detail":"unprocessable"}"#).as_deref(),
        Some("unprocessable")
    );
    assert_eq!(error_message(r#"{"choices":[]}"#), None);
    assert_eq!(error_message("<html>500</html>"), None);
    assert_eq!(error_message(r#"{"error":{"message":"  "}}"#), None);
    assert_eq!(error_message(""), None);
}

#[test]
fn truncates_long_bodies() {
    let body = "a".repeat(50);
    assert_eq!(snippet(&body, 50), body);
    assert_eq!(snippet(&body, 10), format!("{}...", "a".repeat(10)));
    assert_eq!(snippet("  limpio  ", 40), "limpio");
    // Truncation counts characters, not bytes.
    assert_eq!(snippet("aàéè", 3), "aàé...");
}

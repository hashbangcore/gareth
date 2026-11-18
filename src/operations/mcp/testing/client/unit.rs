#[test]
fn retries_legacy_for_uncorrelated_discover_or_fallback_errors() {
    let uncorrelated = ClientInitializeError::UncorrelatedErrorResponse {
        expected: rmcp::model::RequestId::Number(1),
        received: rmcp::model::RequestId::Number(0),
    };
    assert!(should_retry_legacy(&uncorrelated));

    let fallback_error = ClientInitializeError::LegacyFallbackFailed {
        discover: Box::new(ClientInitializeError::JsonRpcError(
            rmcp::model::ErrorData::new(
                rmcp::model::ErrorCode::METHOD_NOT_FOUND,
                "server/discover",
                None,
            ),
        )),
        fallback: Box::new(uncorrelated),
    };
    assert!(should_retry_legacy(&fallback_error));

    assert!(!should_retry_legacy(
        &ClientInitializeError::ConnectionClosed("disconnected".into())
    ));
}

#[test]
fn reads_the_text_of_the_content() {
    let result = serde_json::json!({
        "content": [{ "type": "text", "text": "hello" }]
    });
    assert_eq!(result_text(&result), "hello");
}

#[test]
fn joins_every_text_of_the_content() {
    let result = serde_json::json!({
        "content": [
            { "type": "text", "text": "hello" },
            { "type": "text", "text": "world" }
        ]
    });
    assert_eq!(result_text(&result), "hello\nworld");
}

#[test]
fn keeps_a_part_that_is_not_text() {
    let result = serde_json::json!({
        "content": [{ "type": "image", "data": "abc" }]
    });
    assert!(result_text(&result).contains("image"));
}

#[test]
fn falls_back_to_the_whole_answer() {
    let result = serde_json::json!({ "structuredContent": { "a": 1 } });
    assert!(result_text(&result).contains("structuredContent"));
}

#[test]
fn marks_a_failed_tool() {
    let result = serde_json::json!({
        "content": [{ "type": "text", "text": "it broke" }],
        "isError": true
    });
    assert_eq!(result_text(&result), "The tool failed: it broke");
}

#[cfg(unix)]
#[tokio::test]
async fn stdio_transport_initializes_lists_and_invokes_with_an_embedded_mock_server() {
    let script = r#"
printf 'fixture stderr diagnostic\n' >&2
while IFS= read -r request; do
  id=$(printf '%s\n' "$request" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  [ -n "$id" ] || continue
  case "$request" in
    *'"method":"server/discover"'*)
      printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32601,"message":"legacy MCP server"}}\n' "$id"
      ;;
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":"2025-11-25","capabilities":{"tools":{"listChanged":true}},"serverInfo":{"name":"stdio-fixture","version":"1"},"instructions":"Use the fixture tool."}}\n' "$id"
      ;;
    *'"method":"tools/list"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"tools":[{"name":"fixture_echo","description":"Echo fixture input","inputSchema":{"type":"object","properties":{"text":{"type":"string"}}}}]}}\n' "$id"
      ;;
    *'"method":"tools/call"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"%s"}]}}\n' "$id" "$GARETH_FIXTURE_MESSAGE"
      ;;
  esac
done
"#;
    let server = Server {
        transport: Transport::Stdio {
            command: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
            env: [(
                "GARETH_FIXTURE_MESSAGE".into(),
                "stdio fixture called".into(),
            )]
            .into_iter()
            .collect(),
        },
    };

    let mut client = Client::start(&server).await.unwrap();
    let info = client.initialize().await.unwrap();
    assert_eq!(info.server_info.name, "stdio-fixture");
    assert_eq!(info.instructions.as_deref(), Some("Use the fixture tool."));

    let tools = client.list_tools().await.unwrap();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].name, "fixture_echo");
    assert_eq!(tools[0].description, "Echo fixture input");
    assert_eq!(
        tools[0].parameters()["properties"]["text"]["type"],
        "string"
    );

    let result = client
        .call_tool("fixture_echo", serde_json::json!({ "text": "test" }))
        .await
        .unwrap();
    assert_eq!(result, "stdio fixture called");
    assert!(
        client
            .stderr
            .lock()
            .unwrap()
            .contains("fixture stderr diagnostic")
    );
}

#[cfg(unix)]
#[tokio::test]
async fn retries_legacy_initialization_when_auto_fallback_is_uncorrelated() {
    let marker =
        std::env::temp_dir().join(format!("gareth-mcp-fallback-{}.marker", std::process::id()));
    if marker.exists() {
        std::fs::remove_file(&marker).unwrap();
    }
    let script = r#"
if [ ! -f "$GARETH_FIXTURE_MARKER" ]; then
  touch "$GARETH_FIXTURE_MARKER"
  while IFS= read -r request; do
    id=$(printf '%s\n' "$request" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
    case "$request" in
      *'"method":"server/discover"'*)
        printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32601,"message":"legacy MCP server"}}\n' "$id"
        ;;
      *'"method":"initialize"'*)
        printf '{"jsonrpc":"2.0","id":0,"error":{"code":-32602,"message":"uncorrelated legacy response"}}\n'
        exit 0
        ;;
    esac
  done
else
  while IFS= read -r request; do
    id=$(printf '%s\n' "$request" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
    [ -n "$id" ] || continue
    case "$request" in
      *'"method":"initialize"'*)
        printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":"2025-11-25","capabilities":{"tools":{}},"serverInfo":{"name":"legacy-fixture","version":"1"}}}\n' "$id"
        ;;
    esac
  done
fi
"#;
    let server = Server {
        transport: Transport::Stdio {
            command: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
            env: [(
                "GARETH_FIXTURE_MARKER".into(),
                marker.to_string_lossy().into_owned(),
            )]
            .into_iter()
            .collect(),
        },
    };

    let mut client = Client::start(&server).await.unwrap();
    let info = client.initialize().await.unwrap();

    assert_eq!(info.server_info.name, "legacy-fixture");
    assert_eq!(info.protocol_version, "2025-11-25");
    std::fs::remove_file(marker).unwrap();
}

#[test]
fn appends_captured_stderr_to_transport_errors() {
    let stderr = std::sync::Mutex::new("useful child diagnostic\n".into());
    let error = error_with_stderr("MCP initialization failed".into(), &stderr);
    assert!(error.contains("MCP initialization failed"));
    assert!(error.contains("useful child diagnostic"));
}

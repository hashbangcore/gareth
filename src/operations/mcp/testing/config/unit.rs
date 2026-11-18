use super::*;

fn shape_error(error: ConfigError) -> String {
    error.to_string()
}

#[test]
fn reads_the_servers_of_the_standard_shape() {
    let text = r#"{
        "mcpServers": {
            "nixos": { "command": "mcp-nixos", "args": [], "env": {} },
            "vulnx": { "command": "vulnx", "args": ["mcp"] }
        }
    }"#;

    let config = parse(Path::new("config.json"), text).unwrap();

    assert_eq!(config.servers.len(), 2);
    assert!(
        matches!(&config.server("nixos").unwrap().transport, Transport::Stdio { command, .. } if command == "mcp-nixos")
    );
    assert!(
        matches!(&config.server("vulnx").unwrap().transport, Transport::Stdio { args, .. } if args == &["mcp"])
    );
}

#[test]
fn reads_mcp_servers_and_skill_path_from_one_config() {
    let text = r#"{
        "mcpServers": {
            "filesystem": { "command": "mcp-server-filesystem" }
        },
        "skillsPath": "/home/user/.agents/skills"
    }"#;

    let config = parse(Path::new("gareth.json"), text).unwrap();

    assert_eq!(config.servers.len(), 1);
    assert_eq!(
        config.skills_path.as_deref(),
        Some(Path::new("/home/user/.agents/skills"))
    );
}

#[test]
fn rejects_a_non_string_skill_path() {
    let error = parse(Path::new("gareth.json"), r#"{"skillsPath": []}"#).unwrap_err();

    assert!(error.to_string().contains("`skillsPath` must be a string"));
}

#[test]
fn ignores_the_fields_it_does_not_know() {
    let text = r#"{
        "mcpServers": {
            "nixos": { "type": "local", "command": "mcp-nixos" }
        }
    }"#;

    let config = parse(Path::new("config.json"), text).unwrap();

    assert!(
        matches!(&config.server("nixos").unwrap().transport, Transport::Stdio { command, .. } if command == "mcp-nixos")
    );
}

#[test]
fn reads_a_file_that_holds_the_servers_alone() {
    let text = r#"{ "nixos": { "command": "mcp-nixos" } }"#;

    let config = parse(Path::new("config.json"), text).unwrap();

    assert_eq!(config.servers.len(), 1);
}

#[test]
fn keeps_the_environment_of_a_server() {
    let text = r#"{
        "mcpServers": {
            "nixos": { "command": "mcp-nixos", "env": { "KEY": "value" } }
        }
    }"#;

    let config = parse(Path::new("config.json"), text).unwrap();

    assert!(
        matches!(&config.server("nixos").unwrap().transport, Transport::Stdio { env, .. } if env.get("KEY").is_some_and(|value| value == "value"))
    );
}

#[test]
fn reads_streamable_http_and_https_servers_with_headers() {
    let text = r#"{
        "mcpServers": {
            "gateway": { "type": "http", "url": "https://localhost:39400/mcp", "headers": { "Authorization": "Bearer ${GATEWAY_TOKEN}" } }
        }
    }"#;

    let config = parse(Path::new("config.json"), text).unwrap();
    assert!(
        matches!(&config.server("gateway").unwrap().transport, Transport::Http { url, headers } if url == "https://localhost:39400/mcp" && headers.contains_key("Authorization"))
    );
}

#[test]
fn rejects_http_servers_without_urls_and_unsupported_transports() {
    for text in [
        r#"{"server": {"type": "http"}}"#,
        r#"{"server": {"type": "websocket", "url": "ws://localhost"}}"#,
        r#"{"server": {"type": "http", "url": "ftp://localhost"}}"#,
        r#"{"server": {"type": "http", "url": "http://"}}"#,
    ] {
        assert!(parse(Path::new("config.json"), text).is_err());
    }
}

#[test]
fn refuses_a_file_that_is_not_json() {
    let err = parse(Path::new("config.json"), "not json").unwrap_err();

    assert!(shape_error(err).contains("config.json"));
}

#[test]
fn refuses_a_server_without_a_command() {
    let text = r#"{ "mcpServers": { "nixos": { "args": [] } } }"#;

    let err = parse(Path::new("config.json"), text).unwrap_err();

    assert!(shape_error(err).contains("nixos"));
}

#[test]
fn names_the_servers_it_has_when_one_is_missing() {
    let text = r#"{ "mcpServers": { "nixos": { "command": "mcp-nixos" } } }"#;
    let config = parse(Path::new("config.json"), text).unwrap();

    let err = config.server("vulnx").unwrap_err();

    assert_eq!(
        err.to_string(),
        "no server named vulnx, the configuration has nixos"
    );
}

#[test]
fn reports_a_file_that_is_not_there() {
    let path = std::env::temp_dir().join(format!(
        "gareth-mcp-test-no-existe-{}.json",
        std::process::id()
    ));

    let err = Config::read(&path).unwrap_err();

    assert!(matches!(err, ConfigError::NotFound { .. }));
    assert!(err.to_string().contains("no such file"));
}

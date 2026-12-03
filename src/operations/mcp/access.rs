//! Runs a question against the tools of an MCP server.

use std::path::PathBuf;

use crate::core;
use crate::util::{terminal, text};

use super::client::Client;
use super::config::{Config, ConfigError};
use super::protocol::{Initialize, Tool};

/// The number of times the model may call tools before gareth gives up.
const MAX_TURNS: usize = 12;

/// What the command line says about the server to use.
pub struct Options<'a> {
    /// The name of the server in the configuration.
    pub server: Option<&'a str>,
    /// The question for the model.
    pub prompt: &'a [String],
    /// The path of the configuration file.
    pub config: Option<&'a str>,
    /// Additional system instructions loaded from a skill.
    pub system_instruction: Option<&'a str>,
}

/// Asks the model a question and lets it use the tools of a server.
///
/// # Errors
///
/// Returns an error when the configuration cannot be read, when the server
/// cannot be started, when the question is missing or when the model fails.
pub async fn dispatch(
    service: &core::Service,
    args: &crate::cli::Cli,
    options: &Options<'_>,
    stdin: String,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = match options.config {
        Some(path) => PathBuf::from(path),
        None => Config::default_path(),
    };

    let config = Config::read(&path)?;

    let Some(name) = options.server else {
        return Err("no server given, name one of the servers of the configuration".into());
    };

    let server = config.server(name)?;

    let mut client = Client::start(server).await?;
    let answer = client.initialize().await?;
    let mut offered = client.list_tools().await?;

    let question = question(options.prompt, &stdin);
    let question = if question.trim().is_empty() && options.system_instruction.is_some() {
        "Follow the system instructions and use the available tools as needed.".to_string()
    } else {
        question
    };
    if question.trim().is_empty() {
        return Err("no question given".into());
    }

    let instructions = system_message(
        answer.instructions.as_deref().unwrap_or_default(),
        options.system_instruction,
    );
    let mut tools: Vec<core::Tool> = offered.iter().map(to_tool).collect();
    let mut messages = Vec::new();
    if let Some(instructions) = instructions.as_deref() {
        messages.push(core::Message::system(instructions));
    }
    messages.push(core::Message::user(&question));
    if args.dump {
        terminal::print_prompt(&core::describe(&messages, &tools));
        return Ok(());
    }

    for _ in 0..MAX_TURNS {
        let turn = service.complete_with_tools(&messages, &tools).await?;

        match turn {
            core::Turn::Text(text) => {
                if client.take_tools_changed() {
                    let refreshed = client.list_tools().await?;
                    if refreshed != offered {
                        offered = refreshed;
                        tools = offered.iter().map(to_tool).collect();
                        continue;
                    }
                }
                print_answer(args, &text);
                return Ok(());
            }
            core::Turn::ToolCalls(calls) => {
                if args.verbose {
                    for call in &calls {
                        eprintln!(
                            ":: TOOL CALL ::\n{}({})\n:: END TOOL CALL ::",
                            call.function.name, call.function.arguments
                        );
                    }
                }

                messages.push(core::Message::assistant(calls.clone()));
                let mut results = Vec::with_capacity(calls.len());

                for call in calls {
                    let result = match client
                        .call_tool(&call.function.name, call.arguments())
                        .await
                    {
                        Ok(result) => result,
                        // The model gets the failure and can try another tool.
                        Err(err) => format!("The tool call failed: {err}"),
                    };

                    if args.verbose {
                        eprintln!(":: TOOL RESULT ::\n{result}\n:: END TOOL RESULT ::");
                    }

                    results.push((call, result));
                }

                append_tool_results(&mut messages, &results);

                if client.take_tools_changed() {
                    let refreshed = client.list_tools().await?;
                    if refreshed != offered {
                        offered = refreshed;
                        tools = offered.iter().map(to_tool).collect();
                    }
                }
            }
        }
    }

    Err(format!("the model kept asking for tools after {MAX_TURNS} turns").into())
}

/// Appends every response to a batch of tool calls.
fn append_tool_results(messages: &mut Vec<core::Message>, results: &[(core::ToolCall, String)]) {
    messages.extend(
        results
            .iter()
            .map(|(call, result)| core::Message::tool(call, result)),
    );
}

/// Builds the question of the user from the command line and the input.
fn question(prompt: &[String], stdin: &str) -> String {
    let prompt = prompt.join(" ");
    let stdin = stdin.trim();

    if prompt.is_empty() {
        return stdin.to_string();
    }
    if stdin.is_empty() {
        return prompt;
    }

    format!("{prompt}\n\nAdditional context:\n{stdin}")
}

/// Builds the instructions the model gets from the server.
fn system_message(instructions: &str, skill: Option<&str>) -> Option<String> {
    let parts = [Some(instructions.trim()), skill.map(str::trim)]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();

    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

/// Turns a tool of the server into a tool for the model.
fn to_tool(tool: &Tool) -> core::Tool {
    core::Tool {
        name: tool.name.clone(),
        description: tool.description.clone(),
        parameters: tool.parameters(),
    }
}

/// Prints the servers of the configuration.
pub fn list_servers(config_path: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let names = server_names(config_path)?;

    if names.is_empty() {
        println!("no MCP servers configured");
    } else {
        for name in names {
            println!("{name}");
        }
    }

    Ok(())
}

/// Returns configured MCP server names.
pub fn server_names(config_path: Option<&str>) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let path = config_path
        .map(PathBuf::from)
        .unwrap_or_else(Config::default_path);
    let config = match Config::read(&path) {
        Ok(config) => config,
        Err(ConfigError::NotFound { .. }) if config_path.is_none() => Config::default(),
        Err(error) => return Err(error.into()),
    };

    Ok(config.servers.keys().cloned().collect())
}

/// Prints the identity and tools of a configured MCP server.
pub async fn show_tools(
    config_path: Option<&str>,
    name: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = config_path
        .map(PathBuf::from)
        .unwrap_or_else(Config::default_path);
    let config = Config::read(&path)?;
    let server = config.server(name)?;
    let mut client = Client::start(server).await?;
    let info = client.initialize().await?;
    let tools = client.list_tools().await?;

    print_tools(&tools, &info);
    Ok(())
}

/// Prints the tools a server offers.
fn print_tools(tools: &[Tool], server: &Initialize) {
    println!(
        "{} {} (protocol {})",
        server.server_info.name, server.server_info.version, server.protocol_version
    );

    if tools.is_empty() {
        println!("the server has no tools");
        return;
    }

    for tool in tools {
        println!("{}", tool.name);
        for line in tool.description.lines() {
            println!("    {line}");
        }
        println!();
    }
}

/// Prints the answer of the model.
fn print_answer(args: &crate::cli::Cli, text: &str) {
    let text = text::unescape_newlines(text);
    if args.verbose {
        terminal::print_labeled("LLM", text.trim());
    } else {
        println!("{}", terminal::render_markdown(&text));
    }
}

#[cfg(test)]
#[path = "./testing/access/mod.rs"]
mod tests;

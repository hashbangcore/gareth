//! Gareth, a command line tool for language models.

#![deny(clippy::correctness)]
#![warn(missing_docs)]

mod agents;
mod core;
mod util;

use agents as agent;
use clap::CommandFactory;
use clap::FromArgMatches;
use clap_complete::generate;

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let matches = core::Cli::command().get_matches();
    let args = core::Cli::from_arg_matches(&matches)?;

    if args.trace
        && (args.command.is_some()
            || args.mcp.is_some()
            || args.skill.is_some()
            || !args.prompt.is_empty())
    {
        let mut cmd = core::Cli::command();
        cmd.error(
            clap::error::ErrorKind::ArgumentConflict,
            "--trace cannot be used with subcommands or prompt input",
        )
        .exit();
    }

    if args.trace {
        core::trace::run_trace_server().await?;
        return Ok(());
    }

    match &args.command {
        Some(core::Commands::Completion { shell }) => {
            let mut cmd = core::Cli::command();
            generate(*shell, &mut cmd, "gareth", &mut std::io::stdout());
            return Ok(());
        }
        Some(core::Commands::List { resource }) => {
            match resource {
                core::interface::ListResource::McpServers => {
                    agent::mcp::list_servers(args.config.as_deref())?;
                }
                core::interface::ListResource::Skills => {
                    agent::skills::list(args.config.as_deref())?;
                }
            }
            return Ok(());
        }
        Some(core::Commands::Show { resource }) => {
            match resource {
                core::interface::ShowResource::Mcp { name } => {
                    agent::mcp::show_tools(args.config.as_deref(), name).await?;
                }
                core::interface::ShowResource::Skill { name } => {
                    agent::skills::show_metadata(args.config.as_deref(), name)?;
                }
            }
            return Ok(());
        }
        None => {}
    }

    let stdin = util::get_stdin()?;

    let service = core::Service::new(args.verbose)?;
    let system_instruction = args
        .skill
        .as_deref()
        .map(|name| agent::skills::load(args.config.as_deref(), name))
        .transpose()?;

    execute(&service, &args, stdin, system_instruction.as_deref()).await
}

async fn execute(
    service: &core::Service,
    args: &core::Cli,
    stdin: String,
    system_instruction: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    if args.mcp.is_some() {
        let options = agent::mcp::Options {
            server: args.mcp.as_deref(),
            prompt: &args.prompt,
            config: args.config.as_deref(),
            system_instruction,
        };
        agent::mcp::dispatch(service, args, &options, stdin).await?;
        return Ok(());
    }

    match &args.command {
        Some(core::Commands::Completion { .. })
        | Some(core::Commands::List { .. })
        | Some(core::Commands::Show { .. }) => unreachable!(),
        None => {
            if let Some(prompt_text) = pipeline_request(&args.prompt, &stdin) {
                agent::pipeline::dispatch(service, args, &prompt_text, stdin, system_instruction)
                    .await?;
            } else {
                core::Cli::command().print_help()?;
            }
        }
    }

    Ok(())
}

fn pipeline_request(prompt: &[String], stdin: &str) -> Option<String> {
    let request = prompt.join(" ");
    if request.trim().is_empty() && stdin.trim().is_empty() {
        None
    } else {
        Some(request)
    }
}

#[cfg(test)]
mod tests {
    use super::pipeline_request;

    #[test]
    fn uses_piped_input_when_no_prompt_argument_is_given() {
        assert_eq!(pipeline_request(&[], "hello\n"), Some(String::new()));
    }

    #[test]
    fn shows_help_when_prompt_and_stdin_are_empty() {
        assert_eq!(pipeline_request(&[], " \n\t"), None);
    }

    #[test]
    fn joins_prompt_arguments_and_preserves_piped_context() {
        assert_eq!(
            pipeline_request(&["summarize".into(), "this".into()], "context"),
            Some("summarize this".into())
        );
    }
}

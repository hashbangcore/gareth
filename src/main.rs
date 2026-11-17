//! Gareth, a command line tool for language models.

#![deny(clippy::correctness)]
#![warn(missing_docs)]

mod agents;
mod completion;
mod core;
mod util;

use agents as agent;
use clap::CommandFactory;
use clap::FromArgMatches;

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    clap_complete::CompleteEnv::with_factory(core::Cli::command).complete();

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
            completion::print_script(*shell);
            return Ok(());
        }
        Some(core::Commands::Inspect { provider, model }) => {
            let service = core::Service::new(
                args.verbose,
                args.config.as_deref(),
                Some(provider.as_str()),
                None,
            )?;
            let provider_name = provider.as_str();

            // If --model is specified, extract from cache.
            if let Some(model_name) = model {
                if let Some(block) = core::cache::get_model(provider_name, model_name)? {
                    print!("{block}");
                } else {
                    // Cache miss or expired: fetch fresh first.
                    let body = service.fetch_models_raw().await?;
                    core::cache::put(provider_name, &body)?;
                    if let Some(block) = core::cache::get_model(provider_name, model_name)? {
                        print!("{block}");
                    } else {
                        eprintln!("Model '{model_name}' not found in provider '{provider_name}'");
                        std::process::exit(1);
                    }
                }
                return Ok(());
            }

            // Check cache first.
            if let Some(cached) = core::cache::get(provider_name)? {
                print!("{cached}");
                return Ok(());
            }

            // Fetch from the provider.
            let body = service.fetch_models_raw().await?;
            core::cache::put(provider_name, &body)?;
            print!("{body}");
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
                core::interface::ListResource::Providers => {
                    print_provider_names(
                        &core::ProviderCatalog::read(args.config.as_deref())?.names(),
                    );
                }
                core::interface::ListResource::Models => {
                    let service = core::Service::new(
                        false,
                        args.config.as_deref(),
                        args.provider.as_deref(),
                        args.model.as_deref(),
                    )?;
                    let provider_name = service.provider_name().unwrap_or("default");

                    // Try cache first.
                    let models = if let Some(ids) = core::cache::get_model_ids(provider_name)? {
                        ids
                    } else {
                        // Cache miss or expired: fetch fresh raw response.
                        let body = service.fetch_models_raw().await?;
                        core::cache::put(provider_name, &body)?;
                        core::cache::get_model_ids(provider_name)?.unwrap_or_default()
                    };

                    if models.is_empty() {
                        println!("no models available");
                    } else {
                        for model in models {
                            println!("{model}");
                        }
                    }
                }
            }
            return Ok(());
        }
        Some(core::Commands::Show { resource }) => {
            match resource {
                core::interface::ShowResource::Config => {
                    print!("{}", core::read_config_file(args.config.as_deref())?);
                }
                core::interface::ShowResource::Mcp { name: Some(name) } => {
                    agent::mcp::show_tools(args.config.as_deref(), name).await?;
                }
                core::interface::ShowResource::Mcp { name: None } => {
                    agent::mcp::list_servers(args.config.as_deref())?;
                }
                core::interface::ShowResource::Skill { name: Some(name) } => {
                    agent::skills::show_metadata(args.config.as_deref(), name)?;
                }
                core::interface::ShowResource::Skill { name: None } => {
                    agent::skills::list(args.config.as_deref())?;
                }
                core::interface::ShowResource::Provider {
                    name: Some(name),
                    all,
                } => {
                    core::ProviderCatalog::read(args.config.as_deref())?.show(name, *all)?;
                }
                core::interface::ShowResource::Provider { name: None, .. } => {
                    print_provider_names(
                        &core::ProviderCatalog::read(args.config.as_deref())?.names(),
                    );
                }
            }
            return Ok(());
        }
        None => {}
    }

    let stdin = util::get_stdin()?;

    let service = core::Service::new(
        args.verbose,
        args.config.as_deref(),
        args.provider.as_deref(),
        args.model.as_deref(),
    )?;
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
        | Some(core::Commands::Inspect { .. })
        | Some(core::Commands::List { .. })
        | Some(core::Commands::Show { .. }) => unreachable!(),
        None => {
            let prompt_text = pipeline_request(&args.prompt, &stdin)
                .or_else(|| system_instruction.map(|_| "Follow the system instructions.".into()))
                .map(|prompt| {
                    if prompt.trim().is_empty() && system_instruction.is_some() {
                        "Follow the system instructions.".into()
                    } else {
                        prompt
                    }
                });

            if let Some(prompt_text) = prompt_text {
                agent::pipeline::dispatch(service, args, &prompt_text, stdin, system_instruction)
                    .await?;
            } else {
                core::Cli::command().print_help()?;
            }
        }
    }

    Ok(())
}

fn print_provider_names(names: &[String]) {
    if names.is_empty() {
        println!("no providers configured");
    } else {
        for name in names {
            println!("{name}");
        }
    }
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

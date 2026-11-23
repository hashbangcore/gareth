//! Gareth, a command line tool for language models.

#![deny(clippy::correctness)]
#![warn(missing_docs)]

mod cli;
mod core;
mod operations;
mod util;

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
    clap_complete::CompleteEnv::with_factory(cli::Cli::command).complete();

    let matches = cli::Cli::command().get_matches();
    let args = cli::Cli::from_arg_matches(&matches)?;

    // Auto-refresh cache for providers missing their cache file.
    let missing = core::cache::missing_providers(args.config.as_deref());
    if !missing.is_empty() {
        core::cache::refresh_providers(args.config.as_deref(), &missing).await;
    }

    if args.trace
        && (args.command.is_some()
            || args.mcp.is_some()
            || args.skill.is_some()
            || !args.prompt.is_empty())
    {
        let mut cmd = cli::Cli::command();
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

    if args.profile.is_some() && args.provider.is_some() {
        let mut cmd = cli::Cli::command();
        cmd.error(
            clap::error::ErrorKind::ArgumentConflict,
            "--profile cannot be used with --provider",
        )
        .exit();
    }

    match &args.command {
        Some(cli::Commands::Cache { action }) => {
            match action {
                cli::CacheAction::Update => {
                    core::cache::refresh(args.config.as_deref()).await;
                    println!("Cache updated.");
                    return Ok(());
                }
            }
        }
        Some(cli::Commands::Completion { shell }) => {
            cli::completion::print_script(*shell);
            return Ok(());
        }
        Some(cli::Commands::Script { name, args }) => {
            operations::scripts::run(name, args)?;
            return Ok(());
        }
        Some(cli::Commands::Instruction { mcp, skill, prompt }) => {
            // Re-parse CLI args with the instruction subcommand's values.
            let instruction_args = cli::Cli {
                prompt: prompt.clone(),
                mcp: mcp.clone(),
                skill: skill.clone(),
                provider: args.provider.clone(),
                model: args.model.clone(),
                profile: args.profile.clone(),
                config: args.config.clone(),
                verbose: args.verbose,
                dump: args.dump,
                trace: false,
                command: None,
            };
            let stdin = util::get_stdin()?;
            let service = core::Service::new(
                instruction_args.verbose,
                instruction_args.config.as_deref(),
                instruction_args.provider.as_deref(),
                instruction_args.profile.as_deref(),
                instruction_args.model.as_deref(),
            )?;
            let system_instruction = instruction_args
                .skill
                .as_deref()
                .map(|name| operations::skills::load(instruction_args.config.as_deref(), name))
                .transpose()?;
            execute(&service, &instruction_args, stdin, system_instruction.as_deref()).await?;
            return Ok(());
        }
        Some(cli::Commands::Inspect { provider, model }) => {
            let provider_name = provider.as_str();

            // If --model is specified, extract from cache.
            if let Some(model_name) = model {
                match core::cache::get_model(provider_name, model_name)? {
                    Some(block) => print!("{block}"),
                    None => {
                        eprintln!("Model '{model_name}' not found in cache for provider '{provider_name}'");
                        std::process::exit(1);
                    }
                }
                return Ok(());
            }

            // Read from cache.
            match core::cache::get(provider_name)? {
                Some(cached) => print!("{cached}"),
                None => {
                    eprintln!("No cached data for provider '{provider_name}'");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        Some(cli::Commands::List { resource }) => {
            match resource {
                cli::ListResource::McpServers => {
                    operations::mcp::list_servers(args.config.as_deref())?;
                }
                cli::ListResource::Skills => {
                    operations::skills::list(args.config.as_deref())?;
                }
                cli::ListResource::Scripts => {
                    operations::scripts::list();
                }
                cli::ListResource::Providers => {
                    print_provider_names(
                        &core::ProviderCatalog::read(args.config.as_deref())?.names(),
                    );
                }
                cli::ListResource::Profiles => {
                    print_profiles(
                        &core::ProviderCatalog::read(args.config.as_deref())?.profiles(),
                    );
                }
                cli::ListResource::Models => {
                    let service = core::Service::new(
                        false,
                        args.config.as_deref(),
                        args.provider.as_deref(),
                        args.profile.as_deref(),
                        args.model.as_deref(),
                    )?;
                    let provider_name = service.provider_name().unwrap_or("default");

                    let models = core::cache::get_model_ids(provider_name)?.unwrap_or_default();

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
        Some(cli::Commands::Show { resource }) => {
            match resource {
                cli::ShowResource::Config => {
                    print!("{}", core::read_config_file(args.config.as_deref())?);
                }
                cli::ShowResource::Mcp { name: Some(name) } => {
                    operations::mcp::show_tools(args.config.as_deref(), name).await?;
                }
                cli::ShowResource::Mcp { name: None } => {
                    operations::mcp::list_servers(args.config.as_deref())?;
                }
                cli::ShowResource::Skill { name: Some(name) } => {
                    operations::skills::show_metadata(args.config.as_deref(), name)?;
                }
                cli::ShowResource::Skill { name: None } => {
                    operations::skills::list(args.config.as_deref())?;
                }
                cli::ShowResource::Script { name: Some(name) } => {
                    operations::scripts::show(name)?;
                }
                cli::ShowResource::Script { name: None } => {
                    operations::scripts::list();
                }
                cli::ShowResource::Provider {
                    name: Some(name),
                    all,
                } => {
                    core::ProviderCatalog::read(args.config.as_deref())?.show(name, *all)?;
                }
                cli::ShowResource::Provider { name: None, .. } => {
                    print_provider_names(
                        &core::ProviderCatalog::read(args.config.as_deref())?.names(),
                    );
                }
                cli::ShowResource::Profile { name: Some(name) } => {
                    core::ProviderCatalog::read(args.config.as_deref())?.show_profile(name)?;
                }
                cli::ShowResource::Profile { name: None } => {
                    print_profiles(
                        &core::ProviderCatalog::read(args.config.as_deref())?.profiles(),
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
        args.profile.as_deref(),
        args.model.as_deref(),
    )?;
    let system_instruction = args
        .skill
        .as_deref()
        .map(|name| operations::skills::load(args.config.as_deref(), name))
        .transpose()?;

    execute(&service, &args, stdin, system_instruction.as_deref()).await
}

async fn execute(
    service: &core::Service,
    args: &cli::Cli,
    stdin: String,
    system_instruction: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    if args.mcp.is_some() {
        let options = operations::mcp::Options {
            server: args.mcp.as_deref(),
            prompt: &args.prompt,
            config: args.config.as_deref(),
            system_instruction,
        };
        operations::mcp::dispatch(service, args, &options, stdin).await?;
        return Ok(());
    }

    match &args.command {
        Some(cli::Commands::Cache { .. })
        | Some(cli::Commands::Completion { .. })
        | Some(cli::Commands::Inspect { .. })
        | Some(cli::Commands::List { .. })
        | Some(cli::Commands::Show { .. })
        | Some(cli::Commands::Script { .. })
        | Some(cli::Commands::Instruction { .. }) => unreachable!(),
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
                operations::pipeline::dispatch(
                    service,
                    args,
                    &prompt_text,
                    stdin,
                    system_instruction,
                )
                .await?;
            } else {
                cli::Cli::command().print_help()?;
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

fn print_profiles(profiles: &[String]) {
    if profiles.is_empty() {
        println!("no profiles configured");
    } else {
        for profile in profiles {
            println!("{profile}");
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

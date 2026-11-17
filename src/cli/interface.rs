//! The command line of the tool.

use clap::{Parser, Subcommand};
use clap_complete::engine::ArgValueCompleter;

#[derive(Parser, Debug)]
#[command(
    name = "gareth",
    author,
    version,
    about = "CLI for interacting with language models",
    disable_help_subcommand = true
)]
pub struct Cli {
    /// Prompt passed to the language model
    pub prompt: Vec<String>,

    /// Name of the MCP server in the configuration
    #[arg(
        long,
        value_name = "SERVER",
        add = ArgValueCompleter::new(crate::cli::completion::mcp_candidates)
    )]
    pub mcp: Option<String>,

    /// Name of a skill to add as system instructions
    #[arg(
        long,
        value_name = "SKILL",
        add = ArgValueCompleter::new(crate::cli::completion::skill_candidates)
    )]
    pub skill: Option<String>,

    /// Name of the configured model provider
    #[arg(
        long,
        global = true,
        value_name = "PROVIDER",
        add = ArgValueCompleter::new(crate::cli::completion::provider_candidates)
    )]
    pub provider: Option<String>,

    /// Override the configured model
    #[arg(
        long,
        global = true,
        value_name = "MODEL",
        add = ArgValueCompleter::new(crate::cli::completion::model_candidates)
    )]
    pub model: Option<String>,

    /// Path to the Gareth configuration file
    #[arg(long, global = true, value_hint = clap::ValueHint::FilePath)]
    pub config: Option<String>,

    /// Enable verbose output
    #[arg(short, long)]
    pub verbose: bool,

    /// Print the prompt that would be sent, without sending it
    #[arg(long)]
    pub dump: bool,

    /// Start a trace server to print raw LLM traffic
    #[arg(short = 't', long)]
    pub trace: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

/// The commands that do not process a prompt.
#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Generate shell completion
    Completion { shell: clap_complete::Shell },
    /// List configured resources
    List {
        #[command(subcommand)]
        resource: ListResource,
    },
    /// Show details about a configured resource
    Show {
        #[command(subcommand)]
        resource: ShowResource,
    },
    /// Fetch and cache the raw /models response from a provider
    Inspect {
        /// Name of the configured model provider (required)
        #[arg(long, value_name = "PROVIDER", add = ArgValueCompleter::new(crate::cli::completion::provider_candidates))]
        provider: String,

        /// Filter to show only the block for a specific model
        #[arg(
            long,
            value_name = "MODEL",
            add = ArgValueCompleter::new(crate::cli::completion::model_candidates)
        )]
        model: Option<String>,
    },
}

/// The resource collections that can be listed.
#[derive(Subcommand, Debug)]
#[command(rename_all = "kebab-case")]
pub enum ListResource {
    /// List configured MCP servers
    McpServers,
    /// List configured skills
    Skills,
    /// List models available from the selected provider
    Models,
    /// List configured model providers
    Providers,
}

/// The configured resources that can be inspected.
#[derive(Subcommand, Debug)]
#[command(rename_all = "kebab-case")]
pub enum ShowResource {
    /// Print the active configuration file
    Config,
    /// Show the tools exposed by an MCP server
    Mcp {
        #[arg(add = ArgValueCompleter::new(crate::cli::completion::mcp_candidates))]
        name: Option<String>,
    },
    /// Show a skill's metadata
    Skill {
        #[arg(add = ArgValueCompleter::new(crate::cli::completion::skill_candidates))]
        name: Option<String>,
    },
    /// Show a model provider's settings
    Provider {
        #[arg(add = ArgValueCompleter::new(crate::cli::completion::provider_candidates))]
        name: Option<String>,
        /// Include the provider access token
        #[arg(long)]
        all: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn reads_a_prompt_without_a_prompt_subcommand() {
        let cli = Cli::try_parse_from(["gareth", "summarize", "this"]).unwrap();

        assert_eq!(cli.prompt, ["summarize", "this"]);
        assert!(cli.command.is_none());
    }

    #[test]
    fn reads_an_mcp_server_and_prompt_as_options_and_positionals() {
        let cli =
            Cli::try_parse_from(["gareth", "--mcp", "nixos", "how", "to", "install", "neovim"])
                .unwrap();

        assert_eq!(cli.mcp.as_deref(), Some("nixos"));
        assert_eq!(cli.prompt, ["how", "to", "install", "neovim"]);
    }

    #[test]
    fn reads_mcp_flags_after_the_prompt() {
        let cli = Cli::try_parse_from([
            "gareth",
            "actualiza",
            "la",
            "documentacion",
            "--mcp",
            "filesystem",
        ])
        .unwrap();

        assert_eq!(cli.mcp.as_deref(), Some("filesystem"));
        assert_eq!(cli.prompt, ["actualiza", "la", "documentacion"]);
    }

    #[test]
    fn reads_the_shared_config_path() {
        let cli = Cli::try_parse_from(["gareth", "--config", "/tmp/gareth.json", "hello"]).unwrap();

        assert_eq!(cli.config.as_deref(), Some("/tmp/gareth.json"));
    }

    #[test]
    fn reads_a_skill_with_or_without_an_mcp_server() {
        let cli = Cli::try_parse_from([
            "gareth",
            "--mcp",
            "filesystem",
            "--skill",
            "documentation",
            "update",
            "the",
            "docs",
        ])
        .unwrap();

        assert_eq!(cli.skill.as_deref(), Some("documentation"));
        assert_eq!(cli.mcp.as_deref(), Some("filesystem"));
        assert_eq!(cli.prompt, ["update", "the", "docs"]);

        let cli = Cli::try_parse_from(["gareth", "--skill", "documentation", "summarize"]).unwrap();

        assert_eq!(cli.skill.as_deref(), Some("documentation"));
        assert_eq!(cli.prompt, ["summarize"]);
    }

    #[test]
    fn reads_list_and_show_commands() {
        let cli = Cli::try_parse_from(["gareth", "list", "mcp-servers"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::List {
                resource: ListResource::McpServers
            })
        ));

        let cli = Cli::try_parse_from(["gareth", "show", "mcp", "filesystem"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Show {
                resource: ShowResource::Mcp { name }
            }) if name.as_deref() == Some("filesystem")
        ));

        let cli = Cli::try_parse_from(["gareth", "list", "skills"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::List {
                resource: ListResource::Skills
            })
        ));

        let cli = Cli::try_parse_from(["gareth", "show", "skill", "write-tests"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Commands::Show {
                resource: ShowResource::Skill { name }
            }) if name.as_deref() == Some("write-tests")
        ));
    }

    #[test]
    fn reads_dump_with_the_prompt() {
        let cli = Cli::try_parse_from(["gareth", "--dump", "hello"]).unwrap();

        assert!(cli.dump);
        assert_eq!(cli.prompt, ["hello"]);
    }

    #[test]
    fn keeps_completion_as_a_subcommand() {
        let cli = Cli::try_parse_from(["gareth", "completion", "bash"]).unwrap();

        assert!(matches!(cli.command, Some(Commands::Completion { .. })));
    }

    #[test]
    fn builds_a_valid_command() {
        Cli::command().debug_assert();
    }
}

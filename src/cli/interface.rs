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

    /// Select a provider by profile name
    #[arg(
        long,
        global = true,
        value_name = "PROFILE",
        add = ArgValueCompleter::new(crate::cli::completion::profile_candidates)
    )]
    pub profile: Option<String>,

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
    /// Cache management commands
    Cache {
        #[command(subcommand)]
        action: CacheAction,
    },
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
    /// Run a local agent script from `.agents/scripts`
    Script {
        /// Name of the script to run
        #[arg(value_name = "SCRIPT", add = ArgValueCompleter::new(crate::cli::completion::script_candidates))]
        name: String,
        /// Arguments passed to the script (use `--` to separate from gareth flags)
        #[arg(last = true, add = ArgValueCompleter::new(crate::cli::completion::script_args_candidates))]
        args: Vec<String>,
    },
    /// Send a prompt with system instructions (same as running gareth with --skill/--mcp)
    Instruction {
        /// Name of the MCP server in the configuration
        #[arg(
            long,
            value_name = "SERVER",
            add = ArgValueCompleter::new(crate::cli::completion::mcp_candidates)
        )]
        mcp: Option<String>,

        /// Name of a skill to add as system instructions
        #[arg(
            long,
            value_name = "SKILL",
            add = ArgValueCompleter::new(crate::cli::completion::skill_candidates)
        )]
        skill: Option<String>,

        /// Prompt passed to the language model
        prompt: Vec<String>,
    },
}

/// Cache management actions.
#[derive(Subcommand, Debug)]
pub enum CacheAction {
    /// Force refresh the cache for all configured providers
    Update,
}

/// The resource collections that can be listed.
#[derive(Subcommand, Debug)]
#[command(rename_all = "kebab-case")]
pub enum ListResource {
    /// List configured MCP servers
    McpServers,
    /// List configured skills
    Skills,
    /// List available scripts
    Scripts,
    /// List models available from the selected provider
    Models,
    /// List configured model providers
    Providers,
    /// List configured profiles
    Profiles,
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
    /// Show a script's content
    Script {
        #[arg(add = ArgValueCompleter::new(crate::cli::completion::script_candidates))]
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
    /// Show a profile's provider configuration
    Profile {
        #[arg(add = ArgValueCompleter::new(crate::cli::completion::profile_candidates))]
        name: Option<String>,
    },
}

#[cfg(test)]
#[path = "./testing/interface/mod.rs"]
mod tests;

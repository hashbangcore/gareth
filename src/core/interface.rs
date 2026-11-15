//! The command line of the tool.

use clap::{Parser, Subcommand};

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
    #[arg(long, value_name = "SERVER")]
    pub mcp: Option<String>,

    /// Name of a skill to add as system instructions
    #[arg(long, value_name = "SKILL")]
    pub skill: Option<String>,

    /// Path to the Gareth configuration file
    #[arg(long, value_hint = clap::ValueHint::FilePath)]
    pub config: Option<String>,

    /// List the configured MCP servers
    #[arg(long)]
    pub list: bool,

    /// List the tools of the selected MCP server
    #[arg(long)]
    pub tools: bool,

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
    fn reads_mcp_list_and_tools_flags() {
        let cli = Cli::try_parse_from(["gareth", "--mcp", "nixos", "--tools"]).unwrap();

        assert!(cli.tools);
        assert!(!cli.list);

        let cli = Cli::try_parse_from(["gareth", "--list"]).unwrap();
        assert!(cli.list);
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

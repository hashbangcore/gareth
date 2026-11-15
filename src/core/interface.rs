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

    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Enable verbose output
    #[arg(short, long, global = true)]
    pub verbose: bool,

    /// Print the prompt that would be sent, without sending it
    #[arg(long, global = true)]
    pub dump: bool,

    /// Start a trace server to print raw LLM traffic
    #[arg(short = 't', long)]
    pub trace: bool,
}

/// The tasks the tool can run.
#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Work with the tools of an MCP server
    Mcp {
        /// Name of the server in the configuration
        server: Option<String>,
        /// Question for the model
        prompt: Vec<String>,
        /// Path to the MCP configuration file
        #[arg(long, value_hint = clap::ValueHint::FilePath)]
        config: Option<String>,
        /// List the servers of the configuration
        #[arg(long)]
        list: bool,
        /// List the tools of the server and stop
        #[arg(long)]
        tools: bool,
    },

    /// Process a single prompt
    Prompt {
        /// Prompt provided via the command line
        input: Vec<String>,
    },

    /// Generate shell completion
    Completion { shell: clap_complete::Shell },
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    /// Parses the arguments and returns the server and the question.
    fn mcp_options(args: &[&str]) -> (Option<String>, Vec<String>) {
        let cli = Cli::try_parse_from(args).unwrap();
        let Some(Commands::Mcp { server, prompt, .. }) = cli.command else {
            panic!("expected an mcp command");
        };
        (server, prompt)
    }

    #[test]
    fn reads_the_server_and_the_question() {
        let (server, prompt) =
            mcp_options(&["gareth", "mcp", "nixos", "how", "to", "install", "neovim"]);
        assert_eq!(server.as_deref(), Some("nixos"));
        assert_eq!(prompt, vec!["how", "to", "install", "neovim"]);
    }

    #[test]
    fn reads_the_server_without_a_question() {
        let (server, prompt) = mcp_options(&["gareth", "mcp", "nixos"]);
        assert_eq!(server.as_deref(), Some("nixos"));
        assert!(prompt.is_empty());
    }

    #[test]
    fn reads_the_flags_of_the_mcp_command() {
        let cli = Cli::try_parse_from(["gareth", "mcp", "--list"]).unwrap();
        let Some(Commands::Mcp {
            list,
            tools,
            config,
            ..
        }) = cli.command
        else {
            panic!("expected an mcp command");
        };
        assert!(list);
        assert!(!tools);
        assert!(config.is_none());
    }

    #[test]
    fn reads_the_config_path() {
        let cli = Cli::try_parse_from(["gareth", "mcp", "--config", "/tmp/mcp.json"]).unwrap();
        let Some(Commands::Mcp { config, .. }) = cli.command else {
            panic!("expected an mcp command");
        };
        assert_eq!(config.as_deref(), Some("/tmp/mcp.json"));
    }

    #[test]
    fn reads_the_dump_flag_before_the_subcommand() {
        let cli = Cli::try_parse_from(["gareth", "--dump", "mcp", "--list"]).unwrap();
        assert!(cli.dump);
    }

    #[test]
    fn reads_the_dump_flag_after_the_subcommand() {
        let cli = Cli::try_parse_from(["gareth", "mcp", "--list", "--dump"]).unwrap();
        assert!(cli.dump);
    }

    #[test]
    fn leaves_the_dump_flag_off_by_default() {
        let cli = Cli::try_parse_from(["gareth", "mcp", "--list"]).unwrap();
        assert!(!cli.dump);
    }
}

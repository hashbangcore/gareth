use std::ffi::OsStr;

use clap_complete::engine::CompletionCandidate;

pub fn mcp_candidates(current: &OsStr) -> Vec<CompletionCandidate> {
    candidates(crate::operations::mcp::server_names(config_path().as_deref()), current)
}

pub fn skill_candidates(current: &OsStr) -> Vec<CompletionCandidate> {
    candidates(crate::operations::skills::names(config_path().as_deref()), current)
}

pub fn provider_candidates(current: &OsStr) -> Vec<CompletionCandidate> {
    let names = crate::core::ProviderCatalog::read(config_path().as_deref())
        .map(|providers| providers.names())
        .unwrap_or_default();
    candidates(Ok(names), current)
}

pub fn model_candidates(current: &OsStr) -> Vec<CompletionCandidate> {
    // Try to extract the provider name from CLI args.
    let provider = provider_from_args();
    let names = provider
        .and_then(|p| crate::core::cache::get_model_ids(&p).ok())
        .flatten()
        .unwrap_or_default();
    candidates(Ok(names), current)
}

pub fn profile_candidates(current: &OsStr) -> Vec<CompletionCandidate> {
    let names = crate::core::ProviderCatalog::read(config_path().as_deref())
        .map(|providers| providers.profiles())
        .unwrap_or_default();
    candidates(Ok(names), current)
}

pub fn script_candidates(current: &OsStr) -> Vec<CompletionCandidate> {
    candidates(crate::operations::scripts::names(), current)
}

/// Extracts the provider name from CLI arguments.
///
/// Looks for `--provider <name>` or `--provider=<name>` in the args.
fn provider_from_args() -> Option<String> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].to_str()?;
        if arg == "--provider" {
            return args.get(index + 1)?.to_str().map(str::to_owned);
        }
        if let Some(value) = arg.strip_prefix("--provider=") {
            return Some(value.to_owned());
        }
        index += 1;
    }
    None
}

pub fn candidates(
    names: Result<Vec<String>, Box<dyn std::error::Error>>,
    current: &OsStr,
) -> Vec<CompletionCandidate> {
    let Some(current) = current.to_str() else {
        return Vec::new();
    };

    names
        .unwrap_or_default()
        .into_iter()
        .filter(|name| name.starts_with(current))
        .map(CompletionCandidate::new)
        .collect()
}

fn config_path() -> Option<String> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].to_str()?;
        if arg == "--config" {
            return args.get(index + 1)?.to_str().map(str::to_owned);
        }
        if let Some(path) = arg.strip_prefix("--config=") {
            return Some(path.to_owned());
        }
        index += 1;
    }
    None
}

pub fn print_script(shell: clap_complete::Shell) {
    let executable = match std::env::current_exe() {
        Ok(executable) => executable,
        Err(error) => {
            eprintln!("could not locate the Gareth executable: {error}");
            return;
        }
    };
    let output = match std::process::Command::new(executable)
        .env("COMPLETE", shell.to_string())
        .output()
    {
        Ok(output) => output,
        Err(error) => {
            eprintln!("could not generate shell completion: {error}");
            return;
        }
    };

    if !output.status.success() {
        eprintln!("shell completion generation failed: {}", output.status);
        return;
    }

    print!("{}", String::from_utf8_lossy(&output.stdout));
}

use std::ffi::OsStr;

use clap_complete::engine::CompletionCandidate;

pub fn mcp_candidates(current: &OsStr) -> Vec<CompletionCandidate> {
    candidates(crate::operations::mcp::server_names(config_path().as_deref()), current)
}

pub fn skill_candidates(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(current_str) = current.to_str() else {
        return Vec::new();
    };
    let bare_current = current_str
        .strip_prefix("local:")
        .or_else(|| current_str.strip_prefix("global:"))
        .unwrap_or(current_str);

    let all = crate::operations::skills::all_entries_for_completion(config_path().as_deref())
        .unwrap_or_default();

    let name_counts: std::collections::HashMap<String, usize> = all
        .iter()
        .map(|e| e.name.clone())
        .fold(std::collections::HashMap::new(), |mut map, name| {
            *map.entry(name).or_insert(0) += 1;
            map
        });

    let mut candidates = Vec::new();

    // Determine if user is typing a scope prefix
    let scope_prefix = if current_str.starts_with("local:") {
        Some("local")
    } else if current_str.starts_with("global:") {
        Some("global")
    } else {
        None
    };

    if let Some(prefix) = scope_prefix {
        // User typed `local:` or `global:` — show ALL items from that scope
        for entry in &all {
            let scope_label = entry.scope.label();
            if scope_label == prefix && entry.name.starts_with(bare_current) {
                let candidate_text = format!("{}:{}", scope_label, entry.name);
                if candidate_text.starts_with(current_str) {
                    candidates.push(CompletionCandidate::new(candidate_text));
                }
            }
        }
    } else {
        // No prefix: show bare names for all unique names, plus prefixed for duplicates
        let mut seen_names = std::collections::HashSet::new();
        for entry in &all {
            if entry.name.starts_with(bare_current) {
                if seen_names.insert(entry.name.clone()) {
                    if entry.name.starts_with(current_str) {
                        candidates.push(CompletionCandidate::new(entry.name.clone()));
                    }
                }
            }
        }
        for entry in &all {
            if name_counts[&entry.name] > 1 {
                let candidate_text = format!("{}:{}", entry.scope.label(), entry.name);
                if candidate_text.starts_with(current_str) {
                    candidates.push(CompletionCandidate::new(candidate_text));
                }
            }
        }
    }

    candidates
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
    let Some(current_str) = current.to_str() else {
        return Vec::new();
    };
    let bare_current = current_str
        .strip_prefix("local:")
        .or_else(|| current_str.strip_prefix("global:"))
        .unwrap_or(current_str);

    let all = crate::operations::scripts::all_entries_for_completion();

    let name_counts: std::collections::HashMap<String, usize> = all
        .iter()
        .map(|e| e.name.clone())
        .fold(std::collections::HashMap::new(), |mut map, name| {
            *map.entry(name).or_insert(0) += 1;
            map
        });

    let mut candidates = Vec::new();

    // Determine if user is typing a scope prefix
    let scope_prefix = if current_str.starts_with("local:") {
        Some("local")
    } else if current_str.starts_with("global:") {
        Some("global")
    } else {
        None
    };

    if let Some(prefix) = scope_prefix {
        // User typed `local:` or `global:` — show ALL items from that scope
        for entry in &all {
            let scope_label = entry.scope.label();
            if scope_label == prefix && entry.name.starts_with(bare_current) {
                let candidate_text = format!("{}:{}", scope_label, entry.name);
                if candidate_text.starts_with(current_str) {
                    candidates.push(CompletionCandidate::new(candidate_text));
                }
            }
        }
    } else {
        // No prefix: show bare names for all unique names, plus prefixed for duplicates
        let mut seen_names = std::collections::HashSet::new();
        for entry in &all {
            if entry.name.starts_with(bare_current) {
                if seen_names.insert(entry.name.clone()) {
                    if entry.name.starts_with(current_str) {
                        candidates.push(CompletionCandidate::new(entry.name.clone()));
                    }
                }
            }
        }
        for entry in &all {
            if name_counts[&entry.name] > 1 {
                let candidate_text = format!("{}:{}", entry.scope.label(), entry.name);
                if candidate_text.starts_with(current_str) {
                    candidates.push(CompletionCandidate::new(candidate_text));
                }
            }
        }
    }

    candidates
}

pub fn script_args_candidates(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(current_str) = current.to_str() else {
        return Vec::new();
    };

    let cwd = match std::env::current_dir() {
        Ok(cwd) => cwd,
        Err(_) => return Vec::new(),
    };

    // Determine the directory to list, the relative prefix path, and the file name prefix.
    let (dir, rel_prefix, name_prefix) = if let Some(slash_pos) = current_str.rfind('/') {
        let parent_part = &current_str[..slash_pos];
        let file_part = &current_str[slash_pos + 1..];

        // Resolve the parent directory path.
        let resolved_dir = if parent_part.is_empty() {
            cwd.clone()
        } else {
            let parent_path = cwd.join(parent_part);
            match parent_path.canonicalize() {
                Ok(p) => p,
                Err(_) => return Vec::new(),
            }
        };

        // Build the relative prefix including the trailing slash.
        let rel = if parent_part.is_empty() {
            String::new()
        } else {
            format!("{}/", parent_part)
        };

        (resolved_dir, rel, file_part.to_string())
    } else {
        (cwd, String::new(), current_str.to_string())
    };

    fs_read_dir_candidates(&dir, &rel_prefix, &name_prefix)
}

fn fs_read_dir_candidates(
    dir: &std::path::Path,
    rel_prefix: &str,
    name_prefix: &str,
) -> Vec<CompletionCandidate> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().to_str().map(|n| n.to_string()))
        .filter(|name| name.starts_with(name_prefix))
        .map(|name| {
            let entry_path = dir.join(&name);
            let suffix = if entry_path.is_dir() { "/" } else { " " };
            CompletionCandidate::new(format!("{rel_prefix}{name}{suffix}"))
        })
        .collect()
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

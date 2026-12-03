//! Executes local and global agent scripts from `.agents/scripts`.
//!
//! Scripts are resolved from the local `.agents/scripts` directory (relative to
//! the git repository root or current working directory) and the global
//! `~/.agents/scripts` directory. When the same script name exists in both
//! locations, the local script takes priority.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Scope {
    Local,
    Global,
}

impl Scope {
    fn label(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Global => "global",
        }
    }
}

struct ScriptEntry {
    name: String,
    path: PathBuf,
    scope: Scope,
}

/// Completion entry for scripts (exposed for autocompletion).
#[derive(Clone)]
pub struct CompletionScriptEntry {
    pub name: String,
    pub scope: CompletionScope,
}

#[derive(Clone, Copy, PartialEq)]
pub enum CompletionScope {
    Local,
    Global,
}

impl CompletionScope {
    pub fn label(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Global => "global",
        }
    }
}

/// Runs a named script from `.agents/scripts`.
///
/// Local scripts (in the repository or current directory) take priority over
/// global scripts (in `~/.agents/scripts`). Any additional arguments are
/// forwarded to the script as-is.
///
/// # Errors
///
/// Returns an error when the script name is invalid, no `.agents/scripts`
/// directory exists, the script is not found, or execution fails.
pub fn run(name: &str, args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let script_path = resolve_script(name)?;
    make_executable(&script_path)?;
    execute(&script_path, args)
}

/// Lists scripts from local and global `.agents/scripts` directories.
///
/// Shows all scripts: local scripts first, then global scripts. Unlike
/// `entries()`, this does not filter out global scripts that share a name
/// with a local script — the viewer should see everything available.
pub fn list() {
    let scripts = all_entries();

    if scripts.is_empty() {
        println!("no scripts configured");
    } else {
        for script in scripts {
            println!("{:<6} {}", script.scope.label(), script.name);
        }
    }
}

/// Prints the content of a named script.
///
/// # Errors
///
/// Returns an error when the script name is invalid, the script is not found,
/// or the file cannot be read.
pub fn show(name: &str) -> Result<(), Box<dyn std::error::Error>> {
    let script_path = resolve_script(name)?;
    let content = fs::read_to_string(&script_path)?;
    print!("{content}");
    Ok(())
}

/// Parses a script reference that may include a scope prefix.
///
/// Supports `local:name`, `global:name`, or plain `name` (no prefix).
/// Returns `(scope_filter, bare_name)` where `scope_filter` is `None` when
/// no prefix is provided.
fn parse_script_ref(ref_str: &str) -> (Option<Scope>, &str) {
    if let Some(rest) = ref_str.strip_prefix("local:") {
        (Some(Scope::Local), rest)
    } else if let Some(rest) = ref_str.strip_prefix("global:") {
        (Some(Scope::Global), rest)
    } else {
        (None, ref_str)
    }
}

/// Resolves a script name to its absolute path.
///
/// Validates the name, searches both local and global `.agents/scripts`
/// directories (local first), and returns the canonical path to the script file.
///
/// Supports scope prefixes: `local:name` or `global:name` to target a specific
/// scope when the same name exists in both locations.
fn resolve_script(name: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let (scope_filter, bare_name) = parse_script_ref(name);
    let name_path = Path::new(bare_name);
    let mut components = name_path.components();
    if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid script name").into());
    }

    let all = all_entries();
    all.into_iter()
        .filter(|entry| entry.name == bare_name)
        .filter(|entry| match scope_filter {
            Some(scope) => entry.scope == scope,
            None => true,
        })
        .next()
        .map(|entry| entry.path)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("script '{bare_name}' not found"),
            )
            .into()
        })
}

/// Returns all script entries from local and global directories without filtering.
///
/// Local scripts are listed first, then global scripts. Both are sorted
/// alphabetically within their scope.
fn all_entries() -> Vec<ScriptEntry> {
    let mut local = read_entries(local_scripts_dir(), Scope::Local);
    local.sort_by(|left, right| left.name.cmp(&right.name));

    let mut global = read_entries(global_scripts_dir(), Scope::Global);
    global.sort_by(|left, right| left.name.cmp(&right.name));

    let mut result = local;
    result.extend(global);
    result
}

/// Returns the local `.agents/scripts` directory path.
///
/// If inside a git repository, uses the repository root. Otherwise, uses the
/// current working directory.
fn local_scripts_dir() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_default();
    let base = if let Ok((repo_path, _trust)) = gix_discover::upwards(&cwd) {
        repo_path
            .into_repository_and_work_tree_directories()
            .1
            .map(|work_tree| work_tree.to_path_buf())
            .unwrap_or(cwd)
    } else {
        cwd
    };
    base.join(".agents/scripts")
}

/// Returns the global `~/.agents/scripts` directory path.
fn global_scripts_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".agents/scripts"))
        .unwrap_or_default()
}

/// Reads script entries from the given directory.
///
/// Returns an empty vector if the directory does not exist.
fn read_entries(dir: PathBuf, scope: Scope) -> Vec<ScriptEntry> {
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };

    let mut scripts = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let path = entry.path();
        if path.is_file()
            && let Some(file_name) = entry.file_name().to_str()
        {
            if let Ok(canonical) = fs::canonicalize(&path) {
                scripts.push(ScriptEntry {
                    name: file_name.to_string(),
                    path: canonical,
                    scope,
                });
            }
        }
    }

    scripts
}

/// Returns all script entries for autocompletion.
///
/// Local scripts are listed first, then global scripts. Both are sorted
/// alphabetically within their scope.
pub fn all_entries_for_completion() -> Vec<CompletionScriptEntry> {
    all_entries()
        .into_iter()
        .map(|entry| CompletionScriptEntry {
            name: entry.name,
            scope: match entry.scope {
                Scope::Local => CompletionScope::Local,
                Scope::Global => CompletionScope::Global,
            },
        })
        .collect()
}

/// Ensures a file has the user execute permission bit set.
fn make_executable(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let metadata = fs::metadata(path)?;
        let mut permissions = metadata.permissions();
        permissions.set_mode(permissions.mode() | 0o111);
        fs::set_permissions(path, permissions)?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

/// Executes a script with the given arguments and exits with its status code.
fn execute(script: &Path, args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = std::process::Command::new(script);
    cmd.env_clear();

    for (key, value) in env_vars() {
        cmd.env(key, value);
    }

    cmd.args(args);

    let status = cmd.status().map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("failed to execute script {}: {e}", script.display()),
        )
    })?;

    if status.success() {
        Ok(())
    } else {
        std::process::exit(status.code().unwrap_or(1));
    }
}

/// Returns the environment variables to pass to the script.
///
/// Only includes variables that are currently set in the environment.
fn env_vars() -> Vec<(&'static str, String)> {
    let vars = [
        "EDITOR",
        "HOME",
        "PAGER",
        "PATH",
        "SWAYSOCK",
        "PROMPT",
        "PWD",
        "TERM",
        "XDG_RUNTIME_DIR",
    ];
    vars.into_iter()
        .filter_map(|key| std::env::var(key).ok().map(|v| (key, v)))
        .collect()
}

#[cfg(test)]
#[path = "./testing/scripts/mod.rs"]
mod tests;

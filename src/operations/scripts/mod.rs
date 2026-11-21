//! Executes local agent scripts from `.agents/scripts`.
//!
//! Scripts are resolved relative to the git repository root (`.agents/scripts`)
//! or the current working directory if not inside a git repository.
//! No global or home-directory scripts are supported.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Runs a named script from the local `.agents/scripts` directory.
///
/// Any additional arguments are forwarded to the script as-is.
///
/// # Errors
///
/// Returns an error when the script name is invalid, the `.agents/scripts`
/// directory does not exist, the script is not found, or execution fails.
pub fn run(name: &str, args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let script_path = resolve_script(name)?;
    make_executable(&script_path)?;
    execute(&script_path, args)
}

/// Returns available script names from the local `.agents/scripts` directory.
pub fn names() -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let scripts_dir = scripts_dir()?;
    let mut result = Vec::new();

    for entry in fs::read_dir(&scripts_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file()
            && let Some(file_name) = entry.file_name().to_str()
        {
            result.push(file_name.to_string());
        }
    }

    result.sort();
    Ok(result)
}

/// Resolves a script name to its absolute path.
///
/// Validates the name, locates the `.agents/scripts` directory, and returns
/// the canonical path to the script file.
fn resolve_script(name: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let name_path = Path::new(name);
    let mut components = name_path.components();
    if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid script name").into());
    }

    let scripts_dir = scripts_dir()?;
    let script_path = scripts_dir.join(name);

    if !script_path.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("script '{name}' not found"),
        )
        .into());
    }

    Ok(fs::canonicalize(&script_path)?)
}

/// Returns the `.agents/scripts` directory path.
///
/// If inside a git repository, uses the repository root. Otherwise, uses the
/// current working directory.
///
/// # Errors
///
/// Returns an error if `.agents/scripts` does not exist at the resolved location.
fn scripts_dir() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let cwd = std::env::current_dir()
        .map_err(|e| io::Error::new(e.kind(), "unable to determine current working directory"))?;

    let base = if let Ok((repo_path, _trust)) = gix_discover::upwards(&cwd) {
        repo_path
            .into_repository_and_work_tree_directories()
            .1
            .map(|work_tree| work_tree.to_path_buf())
            .unwrap_or(cwd)
    } else {
        cwd
    };

    let scripts_dir = base.join(".agents/scripts");

    if !scripts_dir.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "no `.agents/scripts` directory found",
        )
        .into());
    }

    Ok(scripts_dir)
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
    let vars = ["EDITOR", "HOME", "PAGER", "PATH", "PROMPT", "PWD", "TERM"];
    vars.into_iter()
        .filter_map(|key| std::env::var(key).ok().map(|v| (key, v)))
        .collect()
}

#[cfg(test)]
#[path = "./testing/scripts/mod.rs"]
mod tests;

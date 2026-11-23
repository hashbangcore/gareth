//! Loads named skills and formats their system instructions.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::operations::mcp::config::Config;

#[derive(Clone, Copy, PartialEq)]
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

struct SkillEntry {
    name: String,
    path: PathBuf,
    scope: Scope,
}

/// Completion entry for skills (exposed for autocompletion).
#[derive(Clone)]
pub struct CompletionSkillEntry {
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

/// Reads a named skill, preferring the repository-local directory.
///
/// # Errors
///
/// Returns an error when the configuration or skill file cannot be read, the
/// skill name is invalid, or the skill directory is not configured.
pub fn load(config: Option<&str>, name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let skill_path = skill_file(config, name)?;
    let content = fs::read_to_string(skill_path)?;
    let instruction = instruction_content(&content);
    if instruction.trim().is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "skill file is empty").into());
    }

    Ok(instruction.trim().to_string())
}

/// Lists skills from the local and configured global directories.
///
/// Shows all skills: local skills first, then global skills. Unlike
/// `entries()`, this does not filter out global skills that share a name
/// with a local skill — the viewer should see everything available.
pub fn list(config: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let skills = all_entries(config)?;

    if skills.is_empty() {
        println!("no skills configured");
    } else {
        for skill in skills {
            println!("{:<6} {}", skill.scope.label(), skill.name);
        }
    }

    Ok(())
}

/// Prints the YAML metadata block of a named skill.
pub fn show_metadata(config: Option<&str>, name: &str) -> Result<(), Box<dyn std::error::Error>> {
    let content = fs::read_to_string(skill_file(config, name)?)?;
    let metadata = skill_metadata(&content).ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "skill has no metadata header")
    })?;

    println!("---\n{metadata}\n---");
    Ok(())
}

/// Parses a skill reference that may include a scope prefix.
///
/// Supports `local:name`, `global:name`, or plain `name` (no prefix).
/// Returns `(scope_filter, bare_name)` where `scope_filter` is `None` when
/// no prefix is provided.
fn parse_skill_ref(ref_str: &str) -> (Option<Scope>, &str) {
    if let Some(rest) = ref_str.strip_prefix("local:") {
        (Some(Scope::Local), rest)
    } else if let Some(rest) = ref_str.strip_prefix("global:") {
        (Some(Scope::Global), rest)
    } else {
        (None, ref_str)
    }
}

fn skill_file(config: Option<&str>, name: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let (scope_filter, bare_name) = parse_skill_ref(name);
    let name_path = Path::new(bare_name);
    let mut components = name_path.components();
    if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid skill name").into());
    }

    let all = all_entries(config)?;
    all.into_iter()
        .filter(|skill| skill.name == bare_name)
        .filter(|skill| match scope_filter {
            Some(scope) => skill.scope == scope,
            None => true,
        })
        .next()
        .map(|skill| skill.path)
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, format!("no skill named `{bare_name}`")).into()
        })
}

/// Returns the local skills directory, preferring the git repository root.
///
/// If the current directory is inside a git repository, uses `.agents/skills`
/// relative to the repository root. Otherwise, falls back to the current
/// working directory.
fn local_skills_root() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_default();
    if let Ok((repo_path, _trust)) = gix_discover::upwards(&cwd) {
        if let Some(work_tree) = repo_path.into_repository_and_work_tree_directories().1 {
            return work_tree.join(".agents/skills");
        }
    }
    cwd.join(".agents/skills")
}

/// Returns all skill entries from local and global directories without filtering.
///
/// Local skills are listed first, then global skills. Both are sorted
/// alphabetically within their scope.
fn all_entries(config: Option<&str>) -> Result<Vec<SkillEntry>, Box<dyn std::error::Error>> {
    let local_root = local_skills_root();
    let mut local = read_entries(&local_root, Scope::Local)?;
    local.sort_by(|left, right| left.name.cmp(&right.name));

    let mut global = match global_skills_root(config)? {
        Some(root) => read_entries(&root, Scope::Global)?,
        None => Vec::new(),
    };
    global.sort_by(|left, right| left.name.cmp(&right.name));

    let mut result = local;
    result.extend(global);
    Ok(result)
}

fn read_entries(root: &Path, scope: Scope) -> Result<Vec<SkillEntry>, Box<dyn std::error::Error>> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };

    let mut skills = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let skill_file = path.join("SKILL.md");
        if path.is_dir() && skill_file.is_file()
            && let Some(name) = entry.file_name().to_str()
        {
            skills.push(SkillEntry {
                name: name.to_string(),
                path: fs::canonicalize(skill_file)?,
                scope,
            });
        }
    }

    Ok(skills)
}

fn global_skills_root(config: Option<&str>) -> Result<Option<PathBuf>, Box<dyn std::error::Error>> {
    let config_path = config
        .map(PathBuf::from)
        .unwrap_or_else(Config::default_path);
    let configured_root = if config.is_none() && !config_path.exists() {
        None
    } else {
        Config::read(&config_path)?.skills_path
    };

    if let Some(skills_path) = configured_root {
        return Ok(Some(if skills_path.is_absolute() {
            skills_path
        } else {
            config_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(skills_path)
        }));
    }

    Ok(std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".agents/skills")))
}

fn skill_metadata(content: &str) -> Option<&str> {
    let content = content.trim_start_matches(['\n', '\r']);
    let content = content.strip_prefix("---\n")?;
    let end = content.find("\n---\n")?;
    Some(&content[..end])
}

/// Returns all skill entries for autocompletion.
///
/// Local skills are listed first, then global skills. Both are sorted
/// alphabetically within their scope.
pub fn all_entries_for_completion(
    config: Option<&str>,
) -> Result<Vec<CompletionSkillEntry>, Box<dyn std::error::Error>> {
    let all = all_entries(config)?;
    Ok(all
        .into_iter()
        .map(|entry| CompletionSkillEntry {
            name: entry.name,
            scope: match entry.scope {
                Scope::Local => CompletionScope::Local,
                Scope::Global => CompletionScope::Global,
            },
        })
        .collect())
}

fn instruction_content(content: &str) -> &str {
    let content = content.trim_start_matches(['\n', '\r']);
    if !content.starts_with("---\n") {
        return content;
    }
    let Some(end) = content.find("\n---\n") else {
        return content;
    };
    &content[end + "\n---\n".len()..]
}

/// Wraps skill content in the system instruction block.
pub fn instruction_block(instruction: &str) -> String {
    format!(
        ":: SYSTEM INSTRUCTION ::\n{}\n:: END SYSTEM INSTRUCTION ::",
        instruction.trim()
    )
}

#[cfg(test)]
#[path = "./testing/skills/mod.rs"]
mod tests;

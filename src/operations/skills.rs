//! Loads named skills and formats their system instructions.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::operations::mcp::config::Config;

#[derive(Clone, Copy)]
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
pub fn list(config: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let skills = entries(config)?;

    if skills.is_empty() {
        println!("no skills configured");
    } else {
        for skill in skills {
            println!("{:<6} {}", skill.scope.label(), skill.name);
        }
    }

    Ok(())
}

/// Returns available skill names, preferring local skills.
pub fn names(config: Option<&str>) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    Ok(entries(config)?
        .into_iter()
        .map(|skill| skill.name)
        .collect())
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

fn skill_file(config: Option<&str>, name: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let name_path = Path::new(name);
    let mut components = name_path.components();
    if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid skill name").into());
    }

    entries(config)?
        .into_iter()
        .find(|skill| skill.name == name)
        .map(|skill| skill.path)
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, format!("no skill named `{name}`")).into()
        })
}

fn entries(config: Option<&str>) -> Result<Vec<SkillEntry>, Box<dyn std::error::Error>> {
    let local_root = std::env::current_dir()?.join(".agents/skills");
    let mut local = read_entries(&local_root, Scope::Local)?;
    local.sort_by(|left, right| left.name.cmp(&right.name));

    let local_names = local
        .iter()
        .map(|skill| skill.name.clone())
        .collect::<BTreeSet<_>>();
    let mut global = match global_skills_root(config)? {
        Some(root) => read_entries(&root, Scope::Global)?,
        None => Vec::new(),
    };
    global.retain(|skill| !local_names.contains(&skill.name));
    global.sort_by(|left, right| left.name.cmp(&right.name));

    local.extend(global);
    Ok(local)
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
        if path.is_dir() && skill_file.is_file() {
            if let Some(name) = entry.file_name().to_str() {
                skills.push(SkillEntry {
                    name: name.to_string(),
                    path: fs::canonicalize(skill_file)?,
                    scope,
                });
            }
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
    let content = content.trim_start_matches(|character| matches!(character, '\n' | '\r'));
    let content = content.strip_prefix("---\n")?;
    let end = content.find("\n---\n")?;
    Some(&content[..end])
}

fn instruction_content(content: &str) -> &str {
    let content = content.trim_start_matches(|character| matches!(character, '\n' | '\r'));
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
mod tests {
    use super::*;

    fn fixture(name: &str) -> (PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("gareth-skills-{}-{name}", std::process::id()));
        let config_path = root.join("config.json");
        fs::create_dir_all(root.join("skills/documentation")).unwrap();
        fs::write(
            &config_path,
            serde_json::json!({ "mcpServers": {}, "skillsPath": "skills" }).to_string(),
        )
        .unwrap();
        fs::write(
            root.join("skills/documentation/SKILL.md"),
            "---\nname: documentation\ndescription: A docs skill\n---\nKeep docs concise.\n",
        )
        .unwrap();
        (root, config_path)
    }

    #[test]
    fn loads_a_named_skill_relative_to_the_config_file() {
        let (root, config_path) = fixture("load");

        let instruction = load(config_path.to_str(), "documentation").unwrap();

        assert_eq!(instruction, "Keep docs concise.");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_skill_names_that_can_escape_the_skills_directory() {
        let (root, config_path) = fixture("traversal");

        let error = load(config_path.to_str(), "../outside").unwrap_err();

        assert_eq!(error.to_string(), "invalid skill name");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn wraps_skill_content_in_a_system_instruction_block() {
        assert_eq!(
            instruction_block("  Keep docs concise.  "),
            ":: SYSTEM INSTRUCTION ::\nKeep docs concise.\n:: END SYSTEM INSTRUCTION ::"
        );
    }
}

//! Loads named skills and formats their system instructions.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use crate::agents::mcp::config::Config;

/// Reads a named skill from the configured skills directory.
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

/// Lists the names of skills available in the configured directory.
pub fn list(config: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let names = names(config)?;

    if names.is_empty() {
        println!("no skills configured");
    } else {
        for name in names {
            println!("{name}");
        }
    }

    Ok(())
}

/// Returns names of skill directories containing `SKILL.md`.
pub fn names(config: Option<&str>) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let skills_root = skills_root(config)?;
    let entries = fs::read_dir(skills_root)?.collect::<Result<Vec<_>, _>>()?;
    let mut names = entries
        .into_iter()
        .filter(|entry| entry.path().is_dir() && entry.path().join("SKILL.md").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect::<Vec<_>>();
    names.sort();

    Ok(names)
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

    Ok(fs::canonicalize(
        skills_root(config)?.join(name).join("SKILL.md"),
    )?)
}

fn skills_root(config: Option<&str>) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let config_path = config
        .map(PathBuf::from)
        .unwrap_or_else(Config::default_path);
    let config = Config::read(&config_path)?;
    let skills_path = config.skills_path.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "`skillsPath` is not set in the Gareth configuration",
        )
    })?;
    let skills_path = if skills_path.is_absolute() {
        skills_path
    } else {
        config_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(skills_path)
    };

    Ok(fs::canonicalize(skills_path)?)
}

fn skill_metadata(content: &str) -> Option<&str> {
    let content = content.strip_prefix("---\n")?;
    let end = content.find("\n---\n")?;
    Some(&content[..end])
}

fn instruction_content(content: &str) -> &str {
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

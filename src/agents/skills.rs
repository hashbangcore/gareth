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
    let name_path = Path::new(name);
    let mut components = name_path.components();
    if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid skill name").into());
    }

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
    let skills_root = fs::canonicalize(skills_path)?;
    let skill_path = fs::canonicalize(skills_root.join(name).join("SKILL.md"))?;
    if !skill_path.starts_with(&skills_root) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "skill file is outside the configured skills directory",
        )
        .into());
    }

    let content = fs::read_to_string(skill_path)?;
    let instruction = instruction_content(&content);
    if instruction.trim().is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "skill file is empty").into());
    }

    Ok(instruction.trim().to_string())
}

fn instruction_content(content: &str) -> &str {
    let Some(content) = content.strip_prefix("---\n") else {
        return content;
    };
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

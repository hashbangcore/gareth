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

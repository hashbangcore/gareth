use super::*;

/// Returns the resolved scripts directory for the current repo.
///
/// Because this test module runs inside the gareth git repository,
/// `scripts_dir()` always resolves to the repo root's `.agents/scripts`.
fn repo_scripts_dir() -> Result<PathBuf, Box<dyn std::error::Error>> {
    scripts_dir()
}

#[test]
fn scripts_dir_resolves_to_repo_root() {
    // This test runs inside the gareth git repo, so scripts_dir should
    // resolve to the repo root's .agents/scripts (or fail if it doesn't exist).
    let result = repo_scripts_dir();
    match result {
        Ok(path) => {
            assert!(path.ends_with(".agents/scripts"));
        }
        Err(e) => {
            // Expected if .agents/scripts doesn't exist in the repo root.
            assert!(e.to_string().contains(".agents/scripts"));
        }
    }
}

#[test]
fn resolve_script_rejects_path_traversal() {
    // resolve_script validates the name before checking the directory,
    // so it rejects traversal attempts regardless of whether .agents/scripts exists.
    let result = resolve_script("../evil.sh");
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.to_string().contains("invalid script name"));
}

#[test]
fn resolve_script_rejects_nested_path() {
    let result = resolve_script("sub/evil.sh");
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.to_string().contains("invalid script name"));
}

#[test]
fn resolve_script_rejects_empty_name() {
    let result = resolve_script("");
    assert!(result.is_err());
}

#[test]
fn make_executable_sets_execute_permission() {
    let tmp = std::env::temp_dir()
        .join(format!("gareth-scripts-perms-{}", std::process::id()));
    fs::create_dir_all(&tmp).unwrap();
    let path = tmp.join("test.sh");
    fs::write(&path, "#!/bin/sh\nexit 0").unwrap();

    make_executable(&path).unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert!(mode & 0o111 != 0, "execute bit should be set");
    }

    fs::remove_dir_all(tmp).unwrap();
}

#[test]
fn make_executable_is_idempotent() {
    let tmp = std::env::temp_dir()
        .join(format!("gareth-scripts-idem-{}", std::process::id()));
    fs::create_dir_all(&tmp).unwrap();
    let path = tmp.join("test.sh");
    fs::write(&path, "#!/bin/sh\nexit 0").unwrap();

    make_executable(&path).unwrap();
    make_executable(&path).unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert!(mode & 0o111 != 0, "execute bit should still be set");
    }

    fs::remove_dir_all(tmp).unwrap();
}

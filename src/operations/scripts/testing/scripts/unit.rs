use super::*;

static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn unique_id(suffix: &str) -> String {
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("gareth-scripts-{}-{}-{}", std::process::id(), n, suffix)
}

#[test]
fn local_scripts_dir_resolves_to_repo_root() {
    let path = local_scripts_dir();
    assert!(path.ends_with(".agents/scripts"));
}

#[test]
fn resolve_script_rejects_path_traversal() {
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

#[test]
fn local_script_takes_priority_over_global_with_same_name() {
    let tmp = std::env::temp_dir().join(unique_id("priority"));
    let local_dir = tmp.join("local/.agents/scripts");
    let global_dir = tmp.join("global/.agents/scripts");
    fs::create_dir_all(&local_dir).unwrap();
    fs::create_dir_all(&global_dir).unwrap();

    fs::write(local_dir.join("hello.sh"), "#!/bin/sh\necho local").unwrap();
    fs::write(global_dir.join("hello.sh"), "#!/bin/sh\necho global").unwrap();
    fs::write(global_dir.join("world.sh"), "#!/bin/sh\necho world").unwrap();

    // Save and override HOME to test global scripts.
    let old_home = std::env::var_os("HOME");
    unsafe { std::env::set_var("HOME", tmp.join("global")) };

    // Change to the local directory to test local scripts.
    let old_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(tmp.join("local")).unwrap();

    let entries_list = entries();
    let names_list = entries_list.iter().map(|e| e.name.as_str()).collect::<Vec<_>>();

    // "hello.sh" should appear once (local priority), "world.sh" should also appear.
    assert_eq!(names_list.iter().filter(|n| **n == "hello.sh").count(), 1);
    assert!(names_list.contains(&"world.sh"));

    // The hello.sh entry should point to the local path.
    let hello = entries_list.iter().find(|e| e.name == "hello.sh").unwrap();
    assert_eq!(hello.scope, Scope::Local);
    assert!(hello.path.to_string_lossy().contains("local"));

    // Restore state.
    std::env::set_current_dir(old_dir).unwrap();
    match old_home {
        Some(h) => unsafe { std::env::set_var("HOME", h) },
        None => unsafe { std::env::remove_var("HOME") },
    }

    fs::remove_dir_all(tmp).unwrap();
}

#[test]
fn names_returns_unique_sorted_scripts() {
    let tmp = std::env::temp_dir().join(unique_id("names"));
    let local_dir = tmp.join("local/.agents/scripts");
    let global_dir = tmp.join("global/.agents/scripts");
    fs::create_dir_all(&local_dir).unwrap();
    fs::create_dir_all(&global_dir).unwrap();

    fs::write(local_dir.join("z.sh"), "#!/bin/sh\nexit 0").unwrap();
    fs::write(global_dir.join("a.sh"), "#!/bin/sh\nexit 0").unwrap();
    fs::write(global_dir.join("z.sh"), "#!/bin/sh\nexit 0").unwrap();

    let old_home = std::env::var_os("HOME");
    unsafe { std::env::set_var("HOME", tmp.join("global")) };
    let old_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(tmp.join("local")).unwrap();

    let names_list = names().unwrap();
    // Local "z.sh" takes priority, global "a.sh" is included, global "z.sh" is excluded.
    assert_eq!(names_list, vec!["a.sh", "z.sh"]);

    std::env::set_current_dir(old_dir).unwrap();
    match old_home {
        Some(h) => unsafe { std::env::set_var("HOME", h) },
        None => unsafe { std::env::remove_var("HOME") },
    }

    fs::remove_dir_all(tmp).unwrap();
}

#[test]
fn resolve_script_finds_global_when_local_does_not_exist() {
    let tmp = std::env::temp_dir().join(unique_id("global"));
    let local_dir = tmp.join("local/.agents/scripts");
    let global_dir = tmp.join("global/.agents/scripts");
    fs::create_dir_all(&local_dir).unwrap();
    fs::create_dir_all(&global_dir).unwrap();

    fs::write(global_dir.join("only_global.sh"), "#!/bin/sh\nexit 0").unwrap();

    let old_home = std::env::var_os("HOME");
    unsafe { std::env::set_var("HOME", tmp.join("global")) };
    let old_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(tmp.join("local")).unwrap();

    let path = resolve_script("only_global.sh").unwrap();
    assert!(path.to_string_lossy().contains("global"));

    std::env::set_current_dir(old_dir).unwrap();
    match old_home {
        Some(h) => unsafe { std::env::set_var("HOME", h) },
        None => unsafe { std::env::remove_var("HOME") },
    }

    fs::remove_dir_all(tmp).unwrap();
}

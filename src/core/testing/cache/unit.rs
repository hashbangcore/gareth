use super::*;
use std::sync::Mutex;

/// Runs a test with `XDG_CACHE_HOME` pointing to a unique temporary directory.
/// Tests are serialized via a global mutex to avoid race conditions.
fn with_isolated_cache<T, F: FnOnce() -> T>(f: F) -> T {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap();
    let tmp = std::env::temp_dir().join(format!(
        "junie-cache-test-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos()
    ));
    unsafe { env::set_var("XDG_CACHE_HOME", &tmp) };
    let result = f();
    unsafe { env::remove_var("XDG_CACHE_HOME") };
    let _ = fs::remove_dir_all(&tmp);
    result
}

#[test]
fn cache_dir_uses_xdg_when_set() {
    with_isolated_cache(|| {
        let dir = cache_dir().unwrap();
        let xdg: PathBuf = env::var_os("XDG_CACHE_HOME").unwrap().into();
        assert!(dir.starts_with(&xdg));
    });
}

#[test]
fn get_returns_none_for_missing_entry() {
    with_isolated_cache(|| {
        let result = get("nonexistent-provider").unwrap();
        assert!(result.is_none());
    });
}

#[test]
fn put_and_get_round_trips() {
    with_isolated_cache(|| {
        let name = "test-provider-rt";
        put(name, r#"{"data":[]}"#).unwrap();

        let body = get(name).unwrap();
        assert_eq!(body.as_deref(), Some(r#"{"data":[]}"#));
    });
}

#[test]
fn get_returns_none_when_expired() {
    with_isolated_cache(|| {
        let name = "expired-provider";
        put(name, r#"{"data":[]}"#).unwrap();

        // Manually expire the global meta file by setting this provider's timestamp to 0.
        let cache = cache_dir().unwrap();
        let mut meta: Meta = serde_json::from_str(
            &fs::read_to_string(meta_path(&cache)).unwrap()
        ).unwrap();
        *meta.fetched_at.get_mut(name).unwrap() = 0;
        let meta_json = serde_json::to_string(&meta).unwrap();
        fs::write(meta_path(&cache), &meta_json).unwrap();

        let body = get(name).unwrap();
        assert!(body.is_none());
    });
}

#[test]
fn get_model_ids_returns_none_for_missing_entry() {
    with_isolated_cache(|| {
        let result = get_model_ids("nonexistent").unwrap();
        assert!(result.is_none());
    });
}

#[test]
fn get_model_ids_extracts_ids_from_data_array() {
    with_isolated_cache(|| {
        let name = "test-provider-ids";
        let body = r#"{
            "data": [
                {"id": "openai/gpt-4", "object": "model"},
                {"id": "openai/gpt-3.5-turbo", "object": "model"}
            ]
        }"#;
        put(name, body).unwrap();

        let ids = get_model_ids(name).unwrap();
        assert_eq!(
            ids,
            Some(vec!["openai/gpt-4".into(), "openai/gpt-3.5-turbo".into()])
        );
    });
}

#[test]
fn get_model_ids_returns_empty_for_empty_data() {
    with_isolated_cache(|| {
        let name = "empty-provider";
        put(name, r#"{"data":[]}"#).unwrap();

        let ids = get_model_ids(name).unwrap();
        assert_eq!(ids, Some(vec![]));
    });
}

#[test]
fn get_model_extracts_matching_model_block() {
    with_isolated_cache(|| {
        let name = "test-provider-model";
        let body = r#"{
            "data": [
                {"id": "openai/gpt-4", "object": "model", "owned_by": "OpenAI"},
                {"id": "openai/gpt-3.5-turbo", "object": "model", "owned_by": "OpenAI"}
            ]
        }"#;
        put(name, body).unwrap();

        let block = get_model(name, "gpt-4").unwrap();
        assert!(block.is_some());
        let json = block.unwrap();
        assert!(json.contains("gpt-4"));
        assert!(json.contains("OpenAI"));
    });
}

#[test]
fn get_model_returns_none_for_no_match() {
    with_isolated_cache(|| {
        let name = "test-provider-no-match";
        let body = r#"{
            "data": [
                {"id": "openai/gpt-4", "object": "model"}
            ]
        }"#;
        put(name, body).unwrap();

        let block = get_model(name, "nonexistent").unwrap();
        assert!(block.is_none());
    });
}

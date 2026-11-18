//! Caches provider model listings with a TTL.

use std::env;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Cache TTL in seconds (24 hours).
const TTL_SECS: u64 = 24 * 3600;

/// Metadata stored alongside a cached response.
#[derive(Serialize, Deserialize)]
struct Meta {
    /// Unix timestamp when the cache entry was created.
    fetched_at: u64,
    /// TTL in seconds.
    ttl: u64,
}

/// Returns the cache directory, creating it if necessary.
fn cache_dir() -> Result<PathBuf, io::Error> {
    let dir = if let Some(path) = env::var_os("XDG_CACHE_HOME") {
        PathBuf::from(path)
    } else {
        let home = env::var_os("HOME").ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "HOME environment variable not set")
        })?;
        PathBuf::from(home).join(".cache")
    };
    let dir = dir.join("gareth").join("providers");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Returns the file path for a provider's cached JSON body.
fn data_path(cache: &PathBuf, name: &str) -> PathBuf {
    cache.join(format!("{name}.json"))
}

/// Returns the file path for a provider's cache metadata.
fn meta_path(cache: &PathBuf, name: &str) -> PathBuf {
    cache.join(format!("{name}.meta.json"))
}

/// Reads a cached response if it exists and is still fresh.
///
/// Returns `Ok(Some(body))` when a valid cached entry is found,
/// `Ok(None)` when there is no cache or it has expired, and `Err`
/// on I/O errors.
pub fn get(name: &str) -> Result<Option<String>, io::Error> {
    let cache = cache_dir()?;
    let meta_path = meta_path(&cache, name);
    let data_path = data_path(&cache, name);

    let meta: Meta = match fs::read_to_string(&meta_path)
        .and_then(|s| serde_json::from_str(&s).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)))
    {
        Ok(m) => m,
        Err(_) => return Ok(None),
    };

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?
        .as_secs();

    if now.saturating_sub(meta.fetched_at) >= meta.ttl {
        return Ok(None);
    }

    fs::read_to_string(&data_path).map(Some)
}

/// Extracts the model IDs from the cached JSON response.
///
/// The /models endpoint typically returns `{"data": [...]}` where each item
/// has an `"id"` field. This function returns all IDs found.
/// If no cache is available, returns `Ok(None)`.
pub fn get_model_ids(name: &str) -> Result<Option<Vec<String>>, io::Error> {
    let body = match get(name)? {
        Some(b) => b,
        None => return Ok(None),
    };

    let value: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    // Look for the "data" array in the response.
    let models_array = value
        .get("data")
        .and_then(|v| v.as_array())
        .or_else(|| value.as_array());

    let ids = models_array
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("id").and_then(|v| v.as_str()).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();

    Ok(Some(ids))
}

/// Extracts a single model object from the cached JSON by model name/id.
///
/// The /models endpoint typically returns `{"data": [...]}` where each item
/// has an `"id"` field. This function searches for the item whose `"id"`
/// matches `model_name` (case-insensitive substring match) and returns
/// its pretty-printed JSON. If not found, returns `Ok(None)`.
pub fn get_model(name: &str, model_name: &str) -> Result<Option<String>, io::Error> {
    let body = match get(name)? {
        Some(b) => b,
        None => return Ok(None),
    };

    let value: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    // Look for the "data" array in the response.
    let models_array = value
        .get("data")
        .and_then(|v| v.as_array())
        .or_else(|| value.as_array());

    let lower = model_name.to_lowercase();
    let matched = models_array.and_then(|arr| {
        arr.iter().find(|item| {
            let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("");
            id.to_lowercase().contains(&lower)
        })
    });

    Ok(matched.map(|v| serde_json::to_string_pretty(v).unwrap_or_default()))
}

/// Writes a fresh response and its metadata to the cache.
pub fn put(name: &str, body: &str) -> Result<(), io::Error> {
    let cache = cache_dir()?;
    let data_path = data_path(&cache, name);
    let meta_path = meta_path(&cache, name);

    fs::write(&data_path, body)?;

    let meta = Meta {
        fetched_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::from_secs(0))
            .as_secs(),
        ttl: TTL_SECS,
    };
    let meta_json = serde_json::to_string(&meta)?;
    fs::write(&meta_path, &meta_json)?;
    Ok(())
}

#[cfg(test)]
#[path = "./testing/cache/mod.rs"]
mod tests;

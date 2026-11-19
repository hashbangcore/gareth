//! Caches provider model listings with a TTL.
//!
//! Cache refresh is manual: use `gareth cache update` to force a refresh,
//! or the program will auto-refresh only on first run when the cache directory
//! doesn't exist yet.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Cache TTL in seconds (24 hours).
const TTL_SECS: u64 = 24 * 3600;

/// Number of seconds before expiry to trigger an early refresh.
const EARLY_REFRESH_SECS: u64 = 10 * 60;

/// Global metadata: one file, per-provider timestamps.
#[derive(Serialize, Deserialize)]
struct Meta {
    /// Per-provider fetch timestamps.
    fetched_at: BTreeMap<String, u64>,
    /// TTL in seconds.
    ttl: u64,
}

/// Returns the cache directory path without creating it.
fn cache_dir_path() -> Result<PathBuf, io::Error> {
    let dir = if let Some(path) = env::var_os("XDG_CACHE_HOME") {
        PathBuf::from(path)
    } else {
        let home = env::var_os("HOME").ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "HOME environment variable not set")
        })?;
        PathBuf::from(home).join(".cache")
    };
    Ok(dir.join("gareth").join("providers"))
}

/// Returns the cache directory, creating it if necessary.
fn cache_dir() -> Result<PathBuf, io::Error> {
    let dir = cache_dir_path()?;
    fs::create_dir_all(&dir)?;
    Ok(dir)
}


/// Returns the list of providers that should be cached but have no `.json` file yet.
///
/// Checks the configuration for providers with `cache != false` and verifies
/// whether their `{name}.json` exists in the cache directory.
pub fn missing_providers(config_path: Option<&str>) -> Vec<String> {
    let catalog = match super::ProviderCatalog::read(config_path) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };

    let cache = match cache_dir_path() {
        Ok(d) => d,
        Err(_) => return Vec::new(),
    };

    catalog
        .names()
        .into_iter()
        .filter(|name| {
            // Skip providers with cache: false.
            if !catalog.should_cache(name.as_str()) {
                return false;
            }
            // Include only if the .json file is missing.
            !data_path(&cache, name).is_file()
        })
        .collect()
}

/// Returns the file path for a provider's cached JSON body.
fn data_path(cache: &Path, name: &str) -> PathBuf {
    cache.join(format!("{name}.json"))
}

/// Returns the file path for the global cache metadata.
fn meta_path(cache: &Path) -> PathBuf {
    cache.join("meta.json")
}

/// Reads a cached response if it exists and is still fresh.
///
/// Returns `Ok(Some(body))` when a valid cached entry is found,
/// `Ok(None)` when there is no cache or it has expired, and `Err`
/// on I/O errors.
pub fn get(name: &str) -> Result<Option<String>, io::Error> {
    let cache = cache_dir()?;
    let data_path = data_path(&cache, name);

    let fetched_at = get_fetched_at(&cache, name)?;
    let Some(fetched_at) = fetched_at else {
        return Ok(None);
    };

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs();

    if now.saturating_sub(fetched_at) >= TTL_SECS {
        return Ok(None);
    }

    fs::read_to_string(&data_path).map(Some)
}

/// Returns the fetch timestamp for a provider, if recorded.
fn get_fetched_at(cache: &Path, name: &str) -> Result<Option<u64>, io::Error> {
    let meta: Meta = match fs::read_to_string(&meta_path(cache))
        .and_then(|s| serde_json::from_str(&s).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)))
    {
        Ok(m) => m,
        Err(_) => return Ok(None),
    };
    Ok(meta.fetched_at.get(name).copied())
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

    fs::write(&data_path, body)?;

    update_meta(&cache, name)?;
    Ok(())
}

/// Updates the global metadata with the current timestamp for a provider.
fn update_meta(cache: &Path, name: &str) -> Result<(), io::Error> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::from_secs(0))
        .as_secs();

    let mut meta = match fs::read_to_string(&meta_path(cache))
        .and_then(|s| serde_json::from_str::<Meta>(&s).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)))
    {
        Ok(m) => m,
        Err(_) => Meta {
            fetched_at: BTreeMap::new(),
            ttl: TTL_SECS,
        },
    };
    meta.fetched_at.insert(name.to_string(), now);

    let meta_json = serde_json::to_string(&meta)?;
    fs::write(&meta_path(cache), &meta_json)?;
    Ok(())
}

/// Refreshes the cache for all configured providers.
///
/// Fetches the latest model listings for every provider that has no cache
/// entry or whose entry has expired. Call this from `gareth cache update`.
pub async fn refresh(config_path: Option<&str>) {
    let catalog = match super::ProviderCatalog::read(config_path) {
        Ok(c) => c,
        Err(_) => return,
    };

    let providers = catalog.names();
    let cache = match cache_dir() {
        Ok(c) => c,
        Err(_) => return,
    };

    // Check which providers need refreshing.
    let now = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs(),
        Err(_) => return,
    };

    let meta = match fs::read_to_string(&meta_path(&cache))
        .and_then(|s| serde_json::from_str::<Meta>(&s).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)))
    {
        Ok(m) => m,
        Err(_) => Meta {
            fetched_at: BTreeMap::new(),
            ttl: TTL_SECS,
        },
    };

    let needs_refresh: Vec<&String> = providers.iter().filter(|name| {
        // Skip providers with cache: false in their config.
        if !catalog.should_cache(name.as_str()) {
            return false;
        }
        match meta.fetched_at.get(name.as_str()) {
            None => true,
            Some(&fetched) => {
                let elapsed = now.saturating_sub(fetched);
                elapsed >= TTL_SECS || elapsed >= (TTL_SECS - EARLY_REFRESH_SECS)
            }
        }
    }).collect();

    for provider_name in needs_refresh {
        let service = match super::Service::new(false, config_path, Some(provider_name.as_str()), None, None) {
            Ok(s) => s,
            Err(_) => continue,
        };

        match service.fetch_models_raw().await {
            Ok(body) => {
                let _ = put(provider_name, &body);
            }
            Err(_) => continue,
        }
    }
}

/// Refreshes the cache only for the specified providers.
///
/// Used at startup to populate missing cache files without refreshing
/// providers that already have valid cache.
pub async fn refresh_providers(config_path: Option<&str>, provider_names: &[String]) {
    if provider_names.is_empty() {
        return;
    }

    let _ = super::ProviderCatalog::read(config_path);

    let _ = cache_dir();

    for provider_name in provider_names {
        let service = match super::Service::new(false, config_path, Some(provider_name.as_str()), None, None) {
            Ok(s) => s,
            Err(_) => continue,
        };

        match service.fetch_models_raw().await {
            Ok(body) => {
                let _ = put(provider_name, &body);
            }
            Err(_) => continue,
        }
    }
}

#[cfg(test)]
#[path = "./testing/cache/mod.rs"]
mod tests;

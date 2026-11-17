//! File attachment types.

/// A file read from disk, keeping the path as the user wrote it.
#[derive(Debug)]
pub struct Attachment {
    /// Path as written by the user (not expanded).
    pub path: String,
    pub content: String,
}

/// Expands a leading `~/` into the given home directory.
pub fn expand_path(path: &str, home: Option<&str>) -> String {
    match (path.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => format!("{}/{}", home, rest),
        _ => path.to_string(),
    }
}



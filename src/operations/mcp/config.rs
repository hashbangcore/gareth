//! The configuration that names the MCP servers.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// A server that gareth can start, as it is written in the configuration.
#[derive(Clone, Debug)]
pub struct Server {
    /// The way to connect to this MCP server.
    pub transport: Transport,
}

/// A supported MCP transport.
#[derive(Clone, Debug)]
pub enum Transport {
    /// Spawn an MCP server and communicate over stdio.
    Stdio {
        command: String,
        args: Vec<String>,
        env: BTreeMap<String, String>,
    },
    /// Connect to a Streamable HTTP endpoint.
    Http {
        url: String,
        headers: BTreeMap<String, String>,
    },
}

/// The servers of the configuration file.
#[derive(Clone, Debug, Default)]
pub struct Config {
    /// The servers, by name.
    pub servers: BTreeMap<String, Server>,
    /// The directory that contains named skill directories.
    pub skills_path: Option<PathBuf>,
}

/// Why a configuration file could not be used.
#[derive(Debug)]
pub enum ConfigError {
    /// There is no file there.
    NotFound {
        /// The path that was looked at.
        path: PathBuf,
    },
    /// The file could not be read.
    Read {
        /// The path of the file.
        path: PathBuf,
        /// What went wrong.
        source: io::Error,
    },
    /// The file does not hold the expected shape.
    Shape {
        /// The path of the file.
        path: PathBuf,
        /// What is wrong with it.
        reason: String,
    },
    /// The configuration has no server with that name.
    Missing {
        /// The name that was asked for.
        name: String,
        /// The names the configuration has.
        available: Vec<String>,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound { path } => {
                write!(f, "{}: no such file", path.display())
            }
            Self::Read { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Shape { path, reason } => write!(f, "{}: {reason}", path.display()),
            Self::Missing { name, available } => {
                write!(f, "no server named {name}")?;
                if !available.is_empty() {
                    write!(f, ", the configuration has {}", available.join(", "))?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ConfigError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// A server as it is written in the file.
#[derive(Debug, Deserialize)]
struct RawServer {
    /// Optional transport kind; omitted means stdio for backwards compatibility.
    #[serde(rename = "type")]
    transport_type: Option<String>,
    /// The program to run for stdio servers.
    command: Option<String>,
    /// The arguments passed to the program.
    #[serde(default)]
    args: Vec<String>,
    /// The environment variables the program gets.
    #[serde(default)]
    env: BTreeMap<String, String>,
    /// Streamable HTTP endpoint URL.
    url: Option<String>,
    /// HTTP headers sent with each request.
    #[serde(default)]
    headers: BTreeMap<String, String>,
}

impl Config {
    /// Reads the configuration of a file.
    ///
    /// # Errors
    ///
    /// Returns an error when the file is not there, when it cannot be read or
    /// when it does not hold the expected shape.
    pub fn read(path: &Path) -> Result<Self, ConfigError> {
        let text = fs::read_to_string(path).map_err(|source| match source.kind() {
            io::ErrorKind::NotFound => ConfigError::NotFound {
                path: path.to_path_buf(),
            },
            _ => ConfigError::Read {
                path: path.to_path_buf(),
                source,
            },
        })?;

        parse(path, &text)
    }

    /// Returns the server with that name.
    ///
    /// # Errors
    ///
    /// Returns an error when the configuration has no server with that name.
    pub fn server(&self, name: &str) -> Result<&Server, ConfigError> {
        self.servers.get(name).ok_or_else(|| ConfigError::Missing {
            name: name.to_string(),
            available: self.servers.keys().cloned().collect(),
        })
    }

    /// Returns the path where the configuration lives by default.
    pub fn default_path() -> PathBuf {
        crate::util::config::default_path()
    }
}

/// Reads the servers of a configuration file.
fn parse(path: &Path, text: &str) -> Result<Config, ConfigError> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|source| ConfigError::Shape {
            path: path.to_path_buf(),
            reason: source.to_string(),
        })?;

    let skills_path = match value.get("skillsPath") {
        Some(serde_json::Value::String(path)) => Some(PathBuf::from(path)),
        Some(_) => {
            return Err(ConfigError::Shape {
                path: path.to_path_buf(),
                reason: "`skillsPath` must be a string".to_string(),
            });
        }
        None => None,
    };
    let servers = value.get("mcpServers").unwrap_or(&value);

    let Some(map) = servers.as_object() else {
        return Err(ConfigError::Shape {
            path: path.to_path_buf(),
            reason: "the servers are not an object".to_string(),
        });
    };

    let mut out = BTreeMap::new();

    for (name, raw) in map {
        if name == "skillsPath" && value.get("mcpServers").is_none() {
            continue;
        }
        let raw: RawServer =
            serde_json::from_value(raw.clone()).map_err(|source| ConfigError::Shape {
                path: path.to_path_buf(),
                reason: format!("the server {name} is wrong: {source}"),
            })?;

        let transport = match raw.transport_type.as_deref().unwrap_or("stdio") {
            "stdio" | "local" => {
                let Some(command) = raw.command else {
                    return Err(ConfigError::Shape {
                        path: path.to_path_buf(),
                        reason: format!("the stdio server {name} is missing `command`"),
                    });
                };
                Transport::Stdio {
                    command,
                    args: raw.args,
                    env: raw.env,
                }
            }
            "http" | "streamable-http" | "streamableHttp" => {
                let Some(url) = raw.url else {
                    return Err(ConfigError::Shape {
                        path: path.to_path_buf(),
                        reason: format!("the HTTP server {name} is missing `url`"),
                    });
                };
                let parsed_url = reqwest::Url::parse(&url).map_err(|err| ConfigError::Shape {
                    path: path.to_path_buf(),
                    reason: format!("the HTTP server {name} URL is invalid: {err}"),
                })?;
                if !matches!(parsed_url.scheme(), "http" | "https")
                    || parsed_url.host_str().is_none()
                {
                    return Err(ConfigError::Shape {
                        path: path.to_path_buf(),
                        reason: format!("the HTTP server {name} URL must use http:// or https://"),
                    });
                }
                Transport::Http {
                    url,
                    headers: raw.headers,
                }
            }
            kind => {
                return Err(ConfigError::Shape {
                    path: path.to_path_buf(),
                    reason: format!("the server {name} has unsupported transport type {kind:?}"),
                });
            }
        };
        out.insert(name.clone(), Server { transport });
    }

    Ok(Config {
        servers: out,
        skills_path,
    })
}

#[cfg(test)]
#[path = "./testing/config/mod.rs"]
mod tests;

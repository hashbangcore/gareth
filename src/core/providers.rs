use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::process::Command;

use serde_json::Value;

use crate::util::config;

#[derive(Clone, Debug, Default)]
struct ProviderFields {
    access: Option<String>,
    endpoint: Option<String>,
    model: Option<String>,
    /// Whether to cache this provider's model listing (default true).
    cache: Option<bool>,
}

/// A profile configuration that references a provider.
#[derive(Clone, Debug)]
enum ProfileConfig {
    /// A string that directly references a provider name.
    Simple(String),
    /// An object with a required provider name and optional model override.
    Object { provider: String, model: Option<String> },
}

/// A resolved provider connection.
#[derive(Clone, Debug)]
pub struct ProviderSettings {
    /// The selected provider name, when it came from the configuration file.
    pub name: Option<String>,
    /// The OpenAI-compatible API base URL.
    pub endpoint: String,
    /// The model sent with completion requests.
    pub model: String,
    /// The bearer token, when the endpoint uses one.
    pub access: Option<String>,
}

/// Named providers, profiles, and their inherited global settings.
#[derive(Clone, Debug, Default)]
pub struct ProviderCatalog {
    global: ProviderFields,
    providers: BTreeMap<String, ProviderFields>,
    profiles: BTreeMap<String, ProfileConfig>,
    configured: bool,
}

impl ProviderCatalog {
    /// Reads provider definitions from the Gareth configuration file.
    pub fn read(config_path: Option<&str>) -> Result<Self, Box<dyn Error>> {
        let path = config::path(config_path);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound && config_path.is_none() => {
                return Ok(Self::default());
            }
            Err(error) => return Err(error.into()),
        };
        let root: Value = serde_json::from_str(&text)?;
        if !root.is_object() {
            return Err(invalid("the configuration must be a JSON object").into());
        }
        let Some(section) = root.get("providers") else {
            return Ok(Self::default());
        };
        let section = section
            .as_object()
            .ok_or_else(|| invalid("`providers` must be an object"))?;

        let mut catalog = Self {
            configured: true,
            ..Self::default()
        };
        for (key, value) in section {
            match key.as_str() {
                "access" | "endpoint" | "model" => {
                    let field = parse_field(key, value)?;
                    match key.as_str() {
                        "access" => catalog.global.access = field,
                        "endpoint" => catalog.global.endpoint = field,
                        "model" => catalog.global.model = field,
                        _ => unreachable!(),
                    }
                }
                name => {
                    let fields = value
                        .as_object()
                        .ok_or_else(|| invalid(format!("provider `{name}` must be an object")))?;
                    let mut provider = ProviderFields::default();
                    for (field_name, field_value) in fields {
                        match field_name.as_str() {
                            "access" => provider.access = parse_field(field_name, field_value)?,
                            "endpoint" => provider.endpoint = parse_field(field_name, field_value)?,
                            "model" => provider.model = parse_field(field_name, field_value)?,
                            "cache" => provider.cache = parse_bool(field_name, field_value)?,
                            _ => {}
                        }
                    }
                    catalog.providers.insert(name.to_string(), provider);
                }
            }
        }

        // Parse profiles section
        if let Some(profiles_section) = root.get("profiles").and_then(|v| v.as_object()) {
            for (profile_name, profile_value) in profiles_section {
                let config = match profile_value {
                    Value::String(provider_name) => {
                        // Validate provider exists
                        if !catalog.providers.contains_key(provider_name.as_str()) {
                            return Err(invalid(format!(
                                "profile `{profile_name}` references unknown provider `{provider_name}`"
                            )).into());
                        }
                        ProfileConfig::Simple(provider_name.clone())
                    }
                    Value::Object(obj) => {
                        let provider_name = obj.get("provider")
                            .and_then(|v| v.as_str())
                            .ok_or_else(|| invalid(format!(
                                "profile `{profile_name}` must have a `provider` field"
                            )))?;
                        // Validate provider exists
                        if !catalog.providers.contains_key(provider_name) {
                            return Err(invalid(format!(
                                "profile `{profile_name}` references unknown provider `{provider_name}`"
                            )).into());
                        }
                        let model = obj.get("model")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        ProfileConfig::Object { provider: provider_name.to_string(), model }
                    }
                    _ => {
                        return Err(invalid(format!(
                            "profile `{profile_name}` must be a string or object"
                        )).into());
                    }
                };
                catalog.profiles.insert(profile_name.clone(), config);
            }
        }

        Ok(catalog)
    }

    /// Returns the configured provider names in sorted order.
    pub fn names(&self) -> Vec<String> {
        self.providers.keys().cloned().collect()
    }

    /// Returns whether a provider should be cached (default true).
    pub fn should_cache(&self, name: &str) -> bool {
        self.providers.get(name).map_or(true, |p| p.cache.unwrap_or(true))
    }

    /// Returns the configured profile names in sorted order.
    pub fn profiles(&self) -> Vec<String> {
        self.profiles.keys().cloned().collect()
    }

    /// Returns the provider name and optional model override for the given profile.
    ///
    /// Returns an error if the profile does not exist.
    pub fn get_by_profile(&self, profile: &str) -> Result<(String, Option<String>), Box<dyn Error>> {
        let config = self.profiles.get(profile).ok_or_else(|| {
            invalid(format!(
                "no profile named `{profile}`; configured profiles: {}",
                self.profiles().join(", ")
            ))
        })?;

        match config {
            ProfileConfig::Simple(provider) => Ok((provider.clone(), None)),
            ProfileConfig::Object { provider, model } => Ok((provider.clone(), model.clone())),
        }
    }

    /// Prints the raw JSON fragment of the profile configuration.
    pub fn show_profile(&self, profile: &str) -> Result<(), Box<dyn Error>> {
        let path = config::path(None);
        let text = fs::read_to_string(&path).map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                invalid("no configuration file found")
            } else {
                error
            }
        })?;
        let root: Value = serde_json::from_str(&text)?;
        let profiles_section = root.get("profiles")
            .and_then(|v| v.as_object())
            .ok_or_else(|| invalid("no profiles section in configuration"))?;

        // Validate the profile exists
        self.profiles.get(profile).ok_or_else(|| {
            invalid(format!(
                "no profile named `{profile}`; configured profiles: {}",
                self.profiles().join(", ")
            ))
        })?;

        let profile_value = profiles_section.get(profile)
            .ok_or_else(|| invalid(format!("profile `{profile}` not found in configuration")))?;

        println!("{}", serde_json::to_string_pretty(profile_value)?);
        Ok(())
    }

    /// Resolves one named provider, inheriting any global fields.
    pub fn resolve(&self, name: &str) -> Result<ProviderSettings, Box<dyn Error>> {
        self.resolve_with_model(name, None)
    }

    fn resolve_with_model(
        &self,
        name: &str,
        model_override: Option<&str>,
    ) -> Result<ProviderSettings, Box<dyn Error>> {
        let provider = self.providers.get(name).ok_or_else(|| {
            let names = self.names();
            let available = if names.is_empty() {
                String::new()
            } else {
                format!("; configured providers: {}", names.join(", "))
            };
            invalid(format!("no provider named `{name}`{available}"))
        })?;

        let access = resolve_optional(
            "access",
            provider.access.as_ref().or(self.global.access.as_ref()),
            name,
        )?;
        let endpoint = resolve_required(
            "endpoint",
            provider.endpoint.as_ref().or(self.global.endpoint.as_ref()),
            name,
        )?;
        let model = match model_override {
            Some(model) if model.trim().is_empty() => {
                return Err(invalid("`--model` must not be empty").into());
            }
            Some(model) => model.to_string(),
            None => resolve_required(
                "model",
                provider.model.as_ref().or(self.global.model.as_ref()),
                name,
            )?,
        };

        Ok(ProviderSettings {
            name: Some(name.to_string()),
            endpoint,
            model,
            access,
        })
    }

    /// Selects a provider by name, profile, or falls back to the general profile.
    pub fn select_with_model(
        &self,
        name: Option<&str>,
        profile: Option<&str>,
        model_override: Option<&str>,
    ) -> Result<ProviderSettings, Box<dyn Error>> {
        if let Some(name) = name {
            return self.resolve_with_model(name, model_override);
        }

        if let Some(profile) = profile {
            let (provider_name, profile_model) = self.get_by_profile(profile)?;
            // Profile model takes precedence over CLI model override
            let effective_model = profile_model.as_deref().or(model_override);
            return self.resolve_with_model(&provider_name, effective_model);
        }

        if !self.configured {
            return ProviderSettings::from_env(model_override);
        }

        // Try to find the "general" profile in the profiles section
        if let Some(general_config) = self.profiles.get("general") {
            let (provider_name, profile_model) = match general_config {
                ProfileConfig::Simple(provider) => (provider.clone(), None),
                ProfileConfig::Object { provider, model } => (provider.clone(), model.clone()),
            };
            let effective_model = profile_model.as_deref().or(model_override);
            return self.resolve_with_model(&provider_name, effective_model);
        }

        // Fallback: use the first provider declared in the config
        if let Some((name, _)) = self.providers.iter().next() {
            return self.resolve_with_model(name, model_override);
        }

        // Last resort: environment variables
        ProviderSettings::from_env(model_override)
    }

    /// Reads and prints a named provider, omitting its access token by default.
    pub fn show(&self, name: &str, include_access: bool) -> Result<(), Box<dyn Error>> {
        let provider = self.resolve(name)?;
        println!("provider: {name}");
        println!("model: {}", provider.model);
        println!("endpoint: {}", provider.endpoint);
        if include_access {
            println!("access: {}", provider.access.as_deref().unwrap_or_default());
        }
        Ok(())
    }
}

impl ProviderSettings {
    /// Loads the legacy environment-based provider settings.
    fn from_env(model_override: Option<&str>) -> Result<Self, Box<dyn Error>> {
        let config = crate::core::config::Config::from_env(model_override)?;

        Ok(Self {
            name: None,
            endpoint: config.endpoint,
            model: config.model,
            access: config.apikey,
        })
    }
}

fn parse_field(name: &str, value: &Value) -> Result<Option<String>, io::Error> {
    match value {
        Value::String(value) => Ok(Some(value.clone())),
        Value::Null => Ok(None),
        _ => Err(invalid(format!("provider field `{name}` must be a string"))),
    }
}

fn parse_bool(name: &str, value: &Value) -> Result<Option<bool>, io::Error> {
    match value {
        Value::Bool(b) => Ok(Some(*b)),
        Value::Null => Ok(None),
        _ => Err(invalid(format!("provider field `{name}` must be a boolean"))),
    }
}

fn resolve_required(
    field: &str,
    value: Option<&String>,
    provider: &str,
) -> Result<String, io::Error> {
    let Some(value) = value else {
        return Err(invalid(format!(
            "provider `{provider}` is missing required field `{field}`"
        )));
    };
    let resolved = resolve_value(field, value, provider)?;
    if resolved.trim().is_empty() {
        return Err(invalid(format!(
            "provider `{provider}` has an empty required field `{field}`"
        )));
    }
    Ok(resolved)
}

fn resolve_optional(
    field: &str,
    value: Option<&String>,
    provider: &str,
) -> Result<Option<String>, io::Error> {
    let Some(value) = value else {
        return Ok(None);
    };

    let resolved = resolve_value(field, value, provider)?;
    if resolved.trim().is_empty() || resolved.trim().eq_ignore_ascii_case("none") {
        Ok(None)
    } else {
        Ok(Some(resolved))
    }
}

fn resolve_value(field: &str, value: &str, provider: &str) -> Result<String, io::Error> {
    let resolved = if let Some(variable) = value
        .strip_prefix("env(")
        .and_then(|value| value.strip_suffix(')'))
    {
        env::var(variable).map_err(|_| {
            invalid(format!(
                "provider `{provider}` field `{field}` references unset environment variable `{variable}`"
            ))
        })?
    } else if let Some(command) = value
        .strip_prefix("sh(")
        .and_then(|value| value.strip_suffix(')'))
    {
        run_shell(command, field, provider)?
    } else {
        value.to_string()
    };

    let resolved = resolved.trim().to_string();
    if value.starts_with("env(") || value.starts_with("sh(") {
        let compact = resolved
            .chars()
            .filter(|ch| !matches!(ch, '\r' | '\n'))
            .collect::<String>();
        Ok(strip_outer_quotes(compact.trim()).to_string())
    } else {
        Ok(resolved)
    }
}

fn run_shell(command: &str, field: &str, provider: &str) -> Result<String, io::Error> {
    let output = match Command::new("dash").arg("-c").arg(command).output() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Command::new("sh").arg("-c").arg(command).output()?
        }
        result => result?,
    };
    if !output.status.success() {
        return Err(invalid(format!(
            "shell command for provider `{provider}` field `{field}` failed with {}",
            output.status
        )));
    }
    String::from_utf8(output.stdout).map_err(|_| {
        invalid(format!(
            "shell output for `{provider}.{field}` is not UTF-8"
        ))
    })
}

fn strip_outer_quotes(value: &str) -> &str {
    let bytes = value.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\'')
            || (bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"'))
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

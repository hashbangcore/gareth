//! The configuration read from the environment.

use crate::core::router::ServiceError;
use crate::util::env::env_var;

/// Configuration resolved from environment variables.
///
/// Gareth is provider agnostic: endpoint, model and key always come from the
/// environment, there is no built-in provider.
pub struct Config {
    /// Base URL of the API, ending at its version path.
    pub endpoint: String,
    /// Name of the model to use.
    pub model: String,
    /// Key sent as a bearer token, when the endpoint asks for one.
    pub apikey: Option<String>,
}

impl Config {
    /// Loads configuration from environment variables.
    ///
    /// # Errors
    ///
    /// Returns an error when the endpoint or the model are not set.
    pub fn from_env(model_override: Option<&str>) -> Result<Self, ServiceError> {
        let endpoint = env_var("GARETH_URL");
        if model_override.is_some_and(|model| model.trim().is_empty()) {
            return Err(ServiceError::Config(
                "`--model` must not be empty".to_string(),
            ));
        }
        let model = model_override
            .map(str::to_string)
            .or_else(|| env_var("GARETH_MODEL"));
        let apikey = env_var("GARETH_API_KEY");

        let missing = missing_vars(endpoint.as_deref(), model.as_deref());
        if !missing.is_empty() {
            return Err(ServiceError::Config(missing_message(&missing)));
        }

        Ok(Self {
            endpoint: endpoint.unwrap_or_default(),
            model: model.unwrap_or_default(),
            apikey,
        })
    }
}

/// Lists the variables that still need to be set.
fn missing_vars(endpoint: Option<&str>, model: Option<&str>) -> Vec<&'static str> {
    [("GARETH_URL", endpoint), ("GARETH_MODEL", model)]
        .into_iter()
        .filter_map(|(name, value)| value.is_none().then_some(name))
        .collect()
}

/// Builds the message that names every missing variable.
fn missing_message(missing: &[&str]) -> String {
    format!("missing {}", missing.join(" and "))
}

#[cfg(test)]
#[path = "./testing/config/mod.rs"]
mod tests;

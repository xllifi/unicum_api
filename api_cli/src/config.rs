use thiserror::Error;

const ENV_PREFIX: &str = "UNICUM_API";

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Please specify {description} with {name} env variable.")]
    Missing {
        name: String,
        description: &'static str,
    },

    #[error("{name} env variable's value must be valid Unicode.")]
    NotUnicode { name: String },
}

fn env_name(suffix: &str) -> String {
    format!("{ENV_PREFIX}_{suffix}")
}

fn required_env(suffix: &str, description: &'static str) -> Result<String, ConfigError> {
    let name = env_name(suffix);
    let value = std::env::var_os(&name).ok_or_else(|| ConfigError::Missing {
        name: name.clone(),
        description,
    })?;
    value
        .into_string()
        .map_err(|_| ConfigError::NotUnicode { name })
}

pub fn database_url() -> Result<String, ConfigError> {
    required_env("DATABASE_URL", "a database URL")
}

pub fn unicum_username() -> Result<String, ConfigError> {
    required_env("UNICUM_USERNAME", "a Unicum username")
}

pub fn unicum_password() -> Result<String, ConfigError> {
    required_env("UNICUM_PASSWORD", "a Unicum password")
}

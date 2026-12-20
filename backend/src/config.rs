//! Settings read from environment variables.

use std::{env, net::SocketAddr};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("{0} is not set")]
    Missing(&'static str),
    #[error("{0} is not valid")]
    Invalid(&'static str),
    #[error("{0} only runs with APP_ENV=development")]
    DevelopmentOnly(&'static str),
}

// No Debug: the database URL holds a password.
pub struct Config {
    pub database_url: String,
    pub bind_addr: SocketAddr,
    development: bool,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let bind_addr = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
        Ok(Self {
            database_url: required("DATABASE_URL")?,
            bind_addr: bind_addr
                .parse()
                .map_err(|_| ConfigError::Invalid("BIND_ADDR"))?,
            // Anything but an explicit "development" counts as production.
            development: env::var("APP_ENV").is_ok_and(|value| value == "development"),
        })
    }

    pub fn require_development(&self, feature: &'static str) -> Result<(), ConfigError> {
        if self.development {
            Ok(())
        } else {
            Err(ConfigError::DevelopmentOnly(feature))
        }
    }
}

pub fn required(name: &'static str) -> Result<String, ConfigError> {
    env::var(name).map_err(|_| ConfigError::Missing(name))
}

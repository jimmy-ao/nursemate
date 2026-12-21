//! Settings read from environment variables.

use std::{env, net::SocketAddr, path::PathBuf};

use sqlx::postgres::{PgConnectOptions, PgSslMode};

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

// No Debug: the database settings hold a password.
pub struct Config {
    pub database: PgConnectOptions,
    pub bind_addr: SocketAddr,
    development: bool,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let bind_addr = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
        Ok(Self {
            database: database()?,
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

/// `DATABASE_URL` locally. In AWS, ECS passes the parts, with the password
/// from Secrets Manager, and the connection must verify the RDS certificate.
fn database() -> Result<PgConnectOptions, ConfigError> {
    if let Ok(url) = env::var("DATABASE_URL") {
        return url
            .parse()
            .map_err(|_| ConfigError::Invalid("DATABASE_URL"));
    }
    let port = match env::var("DATABASE_PORT") {
        Ok(port) => port
            .parse()
            .map_err(|_| ConfigError::Invalid("DATABASE_PORT"))?,
        Err(_) => 5432,
    };
    Ok(PgConnectOptions::new()
        .host(&required("DATABASE_HOST")?)
        .port(port)
        .database(&required("DATABASE_NAME")?)
        .username(&required("DATABASE_USER")?)
        .password(&required("DATABASE_PASSWORD")?)
        .ssl_mode(PgSslMode::VerifyFull)
        .ssl_root_cert(PathBuf::from(required("DATABASE_CA_FILE")?)))
}

pub fn required(name: &'static str) -> Result<String, ConfigError> {
    env::var(name).map_err(|_| ConfigError::Missing(name))
}

//! The database password, read from the RDS-managed secret in Secrets
//! Manager. RDS rotates it, so it is read again every few minutes and new
//! connections use the current one.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use aws_sdk_secretsmanager::Client;
use serde::Deserialize;
use sqlx::{PgPool, postgres::PgConnectOptions};
use thiserror::Error;
use tokio::sync::Mutex;

/// Shorter than any rotation grace period.
const REFRESH_EVERY: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Error)]
pub enum SecretError {
    #[error("could not read the database secret")]
    Read(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("the database secret has no username or password")]
    Malformed,
}

// No Debug: it holds the password.
#[derive(Deserialize)]
struct Credentials {
    username: String,
    password: String,
}

pub struct DatabaseSecret {
    client: Client,
    secret_id: String,
    base: PgConnectOptions,
    read_at: Mutex<Option<Instant>>,
}

impl DatabaseSecret {
    pub fn new(client: Client, secret_id: String, base: PgConnectOptions) -> Arc<Self> {
        Arc::new(Self {
            client,
            secret_id,
            base,
            read_at: Mutex::new(None),
        })
    }

    /// The connection settings with the current username and password.
    pub async fn connect_options(&self) -> Result<PgConnectOptions, SecretError> {
        let value = self
            .client
            .get_secret_value()
            .secret_id(&self.secret_id)
            .send()
            .await
            .map_err(|error| SecretError::Read(Box::new(error)))?;
        let credentials: Credentials = value
            .secret_string()
            .and_then(|text| serde_json::from_str(text).ok())
            .ok_or(SecretError::Malformed)?;
        *self.read_at.lock().await = Some(Instant::now());
        Ok(self
            .base
            .clone()
            .username(&credentials.username)
            .password(&credentials.password))
    }

    /// Reads the secret again if it was read more than a few minutes ago.
    /// Connections already open keep working; only new ones use the result.
    pub async fn refresh_if_stale(&self, pool: &PgPool) {
        let stale = self
            .read_at
            .lock()
            .await
            .is_none_or(|read_at| read_at.elapsed() > REFRESH_EVERY);
        if !stale {
            return;
        }
        match self.connect_options().await {
            Ok(options) => pool.set_connect_options(options),
            Err(error) => tracing::warn!(%error, "keeping the previous database password"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Credentials;

    #[test]
    fn reads_the_rds_managed_secret() {
        // The shape RDS stores, with a made-up password.
        let json = r#"{"username":"nursemate","password":"not-a-real-password"}"#;
        let credentials: Credentials = serde_json::from_str(json).expect("valid secret");
        assert_eq!(credentials.username, "nursemate");
        assert!(serde_json::from_str::<Credentials>(r#"{"username":"nursemate"}"#).is_err());
    }
}

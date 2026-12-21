use std::{error::Error, sync::Arc, time::Duration};

use axum::middleware::{self, Next};

use nursemate_api::{
    AppState, MIGRATOR, app,
    auth::DemoPasswordProvider,
    config::Config,
    database::DatabaseSecret,
    photos::{PhotoStore, S3PhotoStore},
    routes::prescriptions,
};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = Config::from_env()?;
    // Password sign-in is a build-phase stand-in and must never reach production.
    config.require_development("demo password sign-in")?;

    let pool_options = PgPoolOptions::new()
        .max_connections(config.database_max_connections)
        // A paused Aurora database takes about 15 seconds to resume.
        .acquire_timeout(Duration::from_secs(20));
    let (pool, secret) = match &config.database_secret {
        Some(secret_id) => {
            let aws = aws_config::load_from_env().await;
            let secret = DatabaseSecret::new(
                aws_sdk_secretsmanager::Client::new(&aws),
                secret_id.clone(),
                config.database.clone(),
            );
            let pool = pool_options
                .connect_with(secret.connect_options().await?)
                .await?;
            (pool, Some(secret))
        }
        None => (
            pool_options.connect_with(config.database.clone()).await?,
            None,
        ),
    };
    MIGRATOR.run(&pool).await?;

    let photos = S3PhotoStore::from_env(&config).await?;
    // Only the local stand-in: in AWS the bucket is created by Terraform.
    if photos.is_local() {
        photos.create_bucket().await?;
    }
    let photos: Arc<dyn PhotoStore> = Arc::new(photos);
    tokio::spawn(remove_expired_uploads(pool.clone(), photos.clone()));
    let state = AppState {
        identity: Arc::new(DemoPasswordProvider::new(pool.clone())?),
        photos,
        pool: pool.clone(),
    };
    let mut router = app(state);
    if let Some(secret) = secret {
        router = router.layer(middleware::from_fn(move |request, next: Next| {
            let secret = secret.clone();
            let pool = pool.clone();
            async move {
                secret.refresh_if_stale(&pool).await;
                next.run(request).await
            }
        }));
    }
    let listener = TcpListener::bind(config.bind_addr).await?;
    tracing::info!(address = %config.bind_addr, "listening");
    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}

/// Every ten minutes, removes photos that were never completed.
async fn remove_expired_uploads(pool: PgPool, photos: Arc<dyn PhotoStore>) {
    let mut every = tokio::time::interval(std::time::Duration::from_secs(600));
    loop {
        every.tick().await;
        match prescriptions::remove_expired_uploads(&pool, photos.as_ref()).await {
            Ok(0) => {}
            Ok(removed) => tracing::info!(removed, "removed expired uploads"),
            Err(error) => tracing::warn!(%error, "could not remove expired uploads"),
        }
    }
}

async fn shutdown() {
    let interrupt = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
}

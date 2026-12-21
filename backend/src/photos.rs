//! Prescription photos: kept in a private S3 bucket, never in the database.
//! The app uploads and views them through short-lived pre-signed URLs, so the
//! photos never pass through the API, except once to check what was uploaded.

use std::{collections::HashMap, env, sync::Mutex, time::Duration};

use async_trait::async_trait;
use aws_sdk_s3::{Client, config::Credentials, presigning::PresigningConfig};

use crate::{
    config::{Config, ConfigError, required},
    error::ApiError,
};

/// What `fetch` found at a key.
pub enum Fetched {
    Missing,
    TooLarge,
    Bytes(Vec<u8>),
}

#[async_trait]
pub trait PhotoStore: Send + Sync {
    /// A URL the app can PUT one photo to, with this content type, until it expires.
    async fn upload_url(
        &self,
        key: &str,
        content_type: &str,
        expires: Duration,
    ) -> Result<String, ApiError>;
    /// A URL the app can GET the photo from until it expires.
    async fn view_url(&self, key: &str, expires: Duration) -> Result<String, ApiError>;
    /// The photo, if it is there and at most `limit` bytes.
    async fn fetch(&self, key: &str, limit: u64) -> Result<Fetched, ApiError>;
    async fn remove(&self, key: &str) -> Result<(), ApiError>;
}

pub struct S3PhotoStore {
    client: Client,
    bucket: String,
    local: bool,
}

impl S3PhotoStore {
    /// Uses the standard AWS credential chain: the task role in AWS. Locally,
    /// `S3_ENDPOINT` points at the stand-in from `compose.yaml`, with its keys.
    pub async fn from_env(config: &Config) -> Result<Self, ConfigError> {
        let bucket = required("S3_BUCKET")?;
        let shared = aws_config::load_from_env().await;
        let mut builder = aws_sdk_s3::config::Builder::from(&shared);
        let endpoint = env::var("S3_ENDPOINT");
        let local = endpoint.is_ok();
        if let Ok(endpoint) = endpoint {
            config.require_development("S3_ENDPOINT")?;
            let credentials = Credentials::new(
                required("STORAGE_ACCESS_KEY")?,
                required("STORAGE_SECRET_KEY")?,
                None,
                None,
                "compose.yaml",
            );
            builder = builder
                .endpoint_url(endpoint)
                .force_path_style(true)
                .credentials_provider(credentials);
        }
        Ok(Self {
            client: Client::from_conf(builder.build()),
            bucket,
            local,
        })
    }

    /// Whether this is the local stand-in from `compose.yaml`.
    pub fn is_local(&self) -> bool {
        self.local
    }

    /// Creates the bucket if it is missing. Local development only: in AWS the
    /// bucket is made by Terraform.
    pub async fn create_bucket(&self) -> Result<(), Box<aws_sdk_s3::Error>> {
        if self
            .client
            .head_bucket()
            .bucket(&self.bucket)
            .send()
            .await
            .is_ok()
        {
            return Ok(());
        }
        self.client
            .create_bucket()
            .bucket(&self.bucket)
            .send()
            .await
            .map_err(|error| Box::new(aws_sdk_s3::Error::from(error)))?;
        Ok(())
    }

    fn presigning(expires: Duration) -> Result<PresigningConfig, ApiError> {
        PresigningConfig::expires_in(expires).map_err(|_| ApiError::Internal("presigning config"))
    }
}

#[async_trait]
impl PhotoStore for S3PhotoStore {
    async fn upload_url(
        &self,
        key: &str,
        content_type: &str,
        expires: Duration,
    ) -> Result<String, ApiError> {
        let request = self
            .client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .content_type(content_type)
            .presigned(Self::presigning(expires)?)
            .await
            .map_err(|_| ApiError::Internal("presigning an upload"))?;
        Ok(request.uri().to_owned())
    }

    async fn view_url(&self, key: &str, expires: Duration) -> Result<String, ApiError> {
        let request = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .presigned(Self::presigning(expires)?)
            .await
            .map_err(|_| ApiError::Internal("presigning a view"))?;
        Ok(request.uri().to_owned())
    }

    async fn fetch(&self, key: &str, limit: u64) -> Result<Fetched, ApiError> {
        let head = match self
            .client
            .head_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
        {
            Ok(head) => head,
            Err(error) if error.as_service_error().is_some_and(|e| e.is_not_found()) => {
                return Ok(Fetched::Missing);
            }
            Err(_) => return Err(ApiError::Internal("checking an upload")),
        };
        if head
            .content_length()
            .is_none_or(|length| u64::try_from(length).is_ok_and(|length| length > limit))
        {
            return Ok(Fetched::TooLarge);
        }
        let object = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(|_| ApiError::Internal("reading an upload"))?;
        let bytes = object
            .body
            .collect()
            .await
            .map_err(|_| ApiError::Internal("reading an upload"))?
            .into_bytes();
        if bytes.len() as u64 > limit {
            return Ok(Fetched::TooLarge);
        }
        Ok(Fetched::Bytes(bytes.to_vec()))
    }

    async fn remove(&self, key: &str) -> Result<(), ApiError> {
        self.client
            .delete_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(|_| ApiError::Internal("removing an upload"))?;
        Ok(())
    }
}

/// Keeps photos in memory. For tests.
#[derive(Default)]
pub struct MemoryPhotoStore {
    objects: Mutex<HashMap<String, Vec<u8>>>,
}

impl MemoryPhotoStore {
    /// Stands in for the app's upload to a URL from `upload_url`.
    pub fn put(&self, url: &str, bytes: &[u8]) {
        let key = url.trim_start_matches("memory://").to_owned();
        if let Ok(mut objects) = self.objects.lock() {
            objects.insert(key, bytes.to_vec());
        }
    }

    pub fn contains(&self, key: &str) -> bool {
        self.objects
            .lock()
            .is_ok_and(|objects| objects.contains_key(key))
    }
}

#[async_trait]
impl PhotoStore for MemoryPhotoStore {
    async fn upload_url(&self, key: &str, _: &str, _: Duration) -> Result<String, ApiError> {
        Ok(format!("memory://{key}"))
    }

    async fn view_url(&self, key: &str, _: Duration) -> Result<String, ApiError> {
        Ok(format!("memory://{key}"))
    }

    async fn fetch(&self, key: &str, limit: u64) -> Result<Fetched, ApiError> {
        let objects = self
            .objects
            .lock()
            .map_err(|_| ApiError::Internal("memory store"))?;
        Ok(match objects.get(key) {
            None => Fetched::Missing,
            Some(bytes) if bytes.len() as u64 > limit => Fetched::TooLarge,
            Some(bytes) => Fetched::Bytes(bytes.clone()),
        })
    }

    async fn remove(&self, key: &str) -> Result<(), ApiError> {
        if let Ok(mut objects) = self.objects.lock() {
            objects.remove(key);
        }
        Ok(())
    }
}

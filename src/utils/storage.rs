//! Private object storage on Cloudflare R2 (S3 API), for renter photos and
//! documents. Requests are presigned with `rusty-s3` and sent with the shared
//! `reqwest` client; browsers only ever get short-lived presigned GET urls.
//!
//! Env (same names as the `drive` app): `S3_BUCKET`, `S3_ENDPOINT_URL`,
//! `S3_REGION` (default `auto`), `S3_ACCESS_KEY_ID` / `S3_SECRET_ACCESS_KEY`
//! (or `AWS_ACCESS_KEY_ID` / `AWS_SECRET_ACCESS_KEY`). Every key this app writes
//! starts with [`KEY_PREFIX`].

use std::time::Duration;

use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle};

/// Prefix of every object this app stores (the bucket is shared).
pub const KEY_PREFIX: &str = "rent_record/";

/// How long a presigned GET url stays valid.
pub const GET_URL_TTL: Duration = Duration::from_secs(15 * 60);
const WRITE_URL_TTL: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Debug)]
pub struct Storage {
  bucket: Bucket,
  credentials: Credentials,
}

fn var(names: &[&str]) -> Option<String> {
  names.iter().find_map(|name| {
    std::env::var(name)
      .ok()
      .map(|v| v.trim().to_owned())
      .filter(|v| !v.is_empty())
  })
}

impl Storage {
  /// `Ok(None)` when no bucket is configured (uploads are then refused).
  pub fn from_env() -> Result<Option<Self>, String> {
    let Some(name) = var(&["S3_BUCKET"]) else {
      return Ok(None);
    };
    let endpoint = var(&["S3_ENDPOINT_URL"]).ok_or("S3_ENDPOINT_URL must be set with S3_BUCKET")?;
    let region = var(&["AWS_REGION", "S3_REGION"]).unwrap_or_else(|| "auto".to_owned());
    let key = var(&["AWS_ACCESS_KEY_ID", "S3_ACCESS_KEY_ID"])
      .ok_or("S3_ACCESS_KEY_ID must be set with S3_BUCKET")?;
    let secret = var(&["AWS_SECRET_ACCESS_KEY", "S3_SECRET_ACCESS_KEY"])
      .ok_or("S3_SECRET_ACCESS_KEY must be set with S3_BUCKET")?;
    let endpoint = endpoint
      .parse()
      .map_err(|e| format!("S3_ENDPOINT_URL is not a URL: {e}"))?;
    let bucket = Bucket::new(endpoint, UrlStyle::Path, name, region)
      .map_err(|e| format!("invalid S3 bucket settings: {e}"))?;
    Ok(Some(Self {
      bucket,
      credentials: Credentials::new(key, secret),
    }))
  }

  /// A presigned GET url shown inline in the browser.
  pub fn get_url(&self, key: &str, content_type: &str) -> String {
    let mut action = self.bucket.get_object(Some(&self.credentials), key);
    let query = action.query_mut();
    query.insert("response-content-disposition", "inline");
    query.insert("response-content-type", content_type.to_owned());
    query.insert("response-cache-control", "private, max-age=900");
    action.sign(GET_URL_TTL).to_string()
  }

  /// Store `body` at `key`.
  pub async fn put(
    &self,
    http: &reqwest::Client,
    key: &str,
    content_type: &str,
    body: Vec<u8>,
  ) -> Result<(), String> {
    let url = self
      .bucket
      .put_object(Some(&self.credentials), key)
      .sign(WRITE_URL_TTL);
    http
      .put(url)
      .header(reqwest::header::CONTENT_TYPE, content_type)
      .body(body)
      .send()
      .await
      .and_then(|r| r.error_for_status())
      .map(|_| ())
      .map_err(|e| format!("upload to storage failed: {e}"))
  }

  /// Delete `key` (missing objects are not an error).
  pub async fn delete(&self, http: &reqwest::Client, key: &str) -> Result<(), String> {
    let url = self
      .bucket
      .delete_object(Some(&self.credentials), key)
      .sign(WRITE_URL_TTL);
    http
      .delete(url)
      .send()
      .await
      .and_then(|r| r.error_for_status())
      .map(|_| ())
      .map_err(|e| format!("delete from storage failed: {e}"))
  }

  /// Delete several keys, logging failures (used after rows are gone).
  pub async fn delete_all(&self, http: &reqwest::Client, keys: &[String]) {
    for key in keys {
      if let Err(e) = self.delete(http, key).await {
        eprintln!("{e} ({key})");
      }
    }
  }
}

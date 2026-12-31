//! Renter photos and document files.
//!
//! - `POST /api/rooms/upload?renter=<id>[&document=<id>]`: the raw file as the
//!   body (already cropped, resized and encoded by `assets/cropper.js`), its
//!   type in `Content-Type`. Without `document` it replaces the renter's photo.
//!   Images (WebP, JPEG, PNG) and, for documents, PDFs are accepted; the bytes
//!   must match the type. Answers JSON `{ ok, message }`. Admins and adders.
//! - `GET /api/rooms/files/<id>`: redirects to a short-lived presigned R2 url.
//!   Everyone with access.

use serde::Serialize;
use topcoat::{
  Result,
  context::{Cx, context},
  router::{
    BodyLimit,
    content::Json,
    error::{SeeOther, not_found, see_other},
    path_param, query_params,
    request::{Bytes, content_type},
    response::response_headers,
    route,
  },
};

use crate::features::audit::Actor;
use crate::features::auth::{require_access, require_adder};
use crate::features::rooms::{self, UploadTarget};
use crate::state::AppState;
use crate::utils::storage::KEY_PREFIX;

/// Largest file accepted. Vercel functions take request bodies up to 4.5 MB.
pub const MAX_UPLOAD_BYTES: usize = 4 * 1024 * 1024;

#[derive(Serialize)]
pub struct UploadResult {
  ok: bool,
  message: String,
}

fn answer(result: std::result::Result<String, String>) -> Json<UploadResult> {
  Json(match result {
    Ok(message) => UploadResult { ok: true, message },
    Err(message) => UploadResult { ok: false, message },
  })
}

#[query_params]
pub struct UploadQuery {
  renter: Option<i32>,
  document: Option<i32>,
}

/// File types that may be stored, with the extension used in keys.
fn kind_of(
  content_type: &str,
  bytes: &[u8],
  is_document: bool,
) -> Option<(&'static str, &'static str)> {
  let mime = content_type.split(';').next().unwrap_or("").trim();
  let starts = |sig: &[u8]| bytes.starts_with(sig);
  match mime {
    "image/webp" if bytes.len() > 12 && starts(b"RIFF") && &bytes[8..12] == b"WEBP" => {
      Some(("image/webp", "webp"))
    }
    "image/jpeg" if starts(&[0xFF, 0xD8, 0xFF]) => Some(("image/jpeg", "jpg")),
    "image/png" if starts(b"\x89PNG\r\n\x1a\n") => Some(("image/png", "png")),
    "application/pdf" if is_document && starts(b"%PDF-") => Some(("application/pdf", "pdf")),
    _ => None,
  }
}

#[route(POST "/api/rooms/upload", with(BodyLimit::max(MAX_UPLOAD_BYTES + 64 * 1024)))]
pub async fn upload(cx: &Cx, bytes: Bytes) -> Result<Json<UploadResult>> {
  let viewer = require_adder(cx).await?;
  let state = context::<AppState>(cx);
  let (renter_id, document_id) = match query_params::<UploadQuery>(cx) {
    Ok(q) => (q.renter.unwrap_or(0), q.document),
    Err(_) => (0, None),
  };
  if renter_id <= 0 {
    return Ok(answer(Err("Missing renter".to_owned())));
  }
  let Some(storage) = state.config.storage.as_ref() else {
    return Ok(answer(Err(
      "File storage isn't set up on this server.".to_owned(),
    )));
  };
  if bytes.is_empty() {
    return Ok(answer(Err("The file is empty.".to_owned())));
  }
  if bytes.len() > MAX_UPLOAD_BYTES {
    return Ok(answer(Err("The file is larger than 4 MB.".to_owned())));
  }
  let Some((mime, ext)) = kind_of(
    content_type(cx).unwrap_or(""),
    &bytes,
    document_id.is_some(),
  ) else {
    return Ok(answer(Err(if document_id.is_some() {
      "Only photos (WebP, JPEG, PNG) and PDFs can be uploaded.".to_owned()
    } else {
      "Only photos (WebP, JPEG, PNG) can be uploaded.".to_owned()
    })));
  };
  let target = UploadTarget {
    renter_id,
    document_id,
  };
  if let Err(e) = rooms::check_target(&state.db, &target).await {
    return Ok(answer(Err(e)));
  }
  let folder = if document_id.is_some() {
    "documents"
  } else {
    "photos"
  };
  let key = format!(
    "{KEY_PREFIX}renters/{renter_id}/{folder}/{}.{ext}",
    uuid::Uuid::new_v4().simple()
  );
  let size = bytes.len();
  if let Err(e) = storage.put(&state.http, &key, mime, bytes.to_vec()).await {
    eprintln!("{e}");
    return Ok(answer(Err(
      "Couldn't store the file, try again.".to_owned(),
    )));
  }
  let actor = Actor::from_viewer(viewer);
  let result = rooms::add_file(&state.db, actor, &target, &key, mime, size).await;
  Ok(answer(match result {
    Ok((summary, replaced)) => {
      storage.delete_all(&state.http, &replaced).await;
      Ok(summary)
    }
    Err(e) => {
      // The row wasn't written: don't leave the object behind.
      storage.delete_all(&state.http, &[key]).await;
      Err(e)
    }
  }))
}

path_param!(file_id: i32 else not_found);

#[route(GET "/api/rooms/files/{file_id}")]
pub async fn file(cx: &Cx) -> Result<SeeOther> {
  require_access(cx).await?;
  let id = *file_id(cx)?;
  let state = context::<AppState>(cx);
  let storage = state.config.storage.as_ref().ok_or_else(not_found)?;
  let file = rooms::file(&state.db, id)
    .await
    .ok()
    .flatten()
    .ok_or_else(not_found)?;
  // Browsers may reuse the redirect while the signed url is still valid.
  response_headers(cx).append(
    http::header::CACHE_CONTROL,
    http::HeaderValue::from_static("private, max-age=600"),
  );
  Ok(see_other(
    storage.get_url(&file.object_key, &file.content_type),
  ))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn file_kinds_must_match_their_bytes() {
    let webp = b"RIFF\x10\x00\x00\x00WEBPVP8 ";
    assert_eq!(
      kind_of("image/webp", webp, false),
      Some(("image/webp", "webp"))
    );
    assert_eq!(kind_of("image/jpeg", webp, false), None);
    assert_eq!(
      kind_of("image/jpeg", &[0xFF, 0xD8, 0xFF, 0xE0], false),
      Some(("image/jpeg", "jpg"))
    );
    assert_eq!(
      kind_of("application/pdf", b"%PDF-1.7", true),
      Some(("application/pdf", "pdf"))
    );
    assert_eq!(kind_of("application/pdf", b"%PDF-1.7", false), None);
    assert_eq!(kind_of("text/html", b"<html>", true), None);
  }
}

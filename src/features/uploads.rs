//! Renter photos and document files.
//!
//! - `POST /api/rooms/upload?renter=<id>[&document=<id>]`: the raw file as the
//!   body (already cropped, resized and encoded by `assets/cropper.js`), its
//!   type in `Content-Type`. Without `document` it replaces the renter's photo.
//!   Images (normally WebP; also JPEG, PNG, AVIF, GIF, BMP) and, for documents,
//!   PDFs are accepted. The bytes decide the type; a `Content-Type` naming
//!   another one is refused. Answers JSON `{ ok, message }`. Admins and adders.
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
use crate::features::lang::Msg;
use crate::features::rooms::{self, UploadTarget};
use crate::msg;
use crate::state::AppState;
use crate::utils::storage::KEY_PREFIX;

/// Largest file accepted. Vercel functions take request bodies up to 4.5 MB.
pub const MAX_UPLOAD_BYTES: usize = 4 * 1024 * 1024;

#[derive(Serialize)]
pub struct UploadResult {
  ok: bool,
  message: String,
}

fn answer(cx: &Cx, result: std::result::Result<Msg, Msg>) -> Json<UploadResult> {
  Json(match result {
    Ok(message) => UploadResult {
      ok: true,
      message: message.text(cx),
    },
    Err(message) => UploadResult {
      ok: false,
      message: message.text(cx),
    },
  })
}

#[query_params]
pub struct UploadQuery {
  renter: Option<i32>,
  document: Option<i32>,
}

/// The file's type and the extension used in keys, from its first bytes. `None`
/// if it may not be stored, or if `content_type` names a different type (a
/// missing or generic one is fine).
fn kind_of(
  content_type: &str,
  bytes: &[u8],
  is_document: bool,
) -> Option<(&'static str, &'static str)> {
  let starts = |sig: &[u8]| bytes.starts_with(sig);
  let kind = if starts(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
    ("image/webp", "webp")
  } else if starts(&[0xFF, 0xD8, 0xFF]) {
    ("image/jpeg", "jpg")
  } else if starts(b"\x89PNG\r\n\x1a\n") {
    ("image/png", "png")
  } else if is_document && starts(b"%PDF-") {
    ("application/pdf", "pdf")
  } else {
    return None;
  };
  let claimed = content_type
    .split(';')
    .next()
    .unwrap_or("")
    .trim()
    .to_ascii_lowercase();
  let matches = match claimed.as_str() {
    "" | "application/octet-stream" => true,
    "image/jpg" => kind.0 == "image/jpeg",
    mime => mime == kind.0,
  };
  matches.then_some(kind)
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
    return Ok(answer(cx, Err(msg!(upload_err_renter))));
  }
  let Some(storage) = state.config.storage.as_ref() else {
    return Ok(answer(cx, Err(msg!(upload_err_no_storage))));
  };
  if bytes.is_empty() {
    return Ok(answer(cx, Err(msg!(upload_err_empty))));
  }
  if bytes.len() > MAX_UPLOAD_BYTES {
    return Ok(answer(cx, Err(msg!(upload_err_too_large))));
  }
  let Some((mime, ext)) = kind_of(
    content_type(cx).unwrap_or(""),
    &bytes,
    document_id.is_some(),
  ) else {
    return Ok(answer(
      cx,
      Err(if document_id.is_some() {
        msg!(upload_err_type_document)
      } else {
        msg!(upload_err_type_photo)
      }),
    ));
  };
  let target = UploadTarget {
    renter_id,
    document_id,
  };
  if let Err(e) = rooms::check_target(&state.db, &target).await {
    return Ok(answer(cx, Err(e)));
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
    return Ok(answer(cx, Err(msg!(upload_err_store))));
  }
  let actor = Actor::from_viewer(viewer);
  let result = rooms::add_file(&state.db, actor, &target, &key, mime, size).await;
  Ok(answer(
    cx,
    match result {
      Ok((summary, replaced)) => {
        storage.delete_all(&state.http, &replaced).await;
        Ok(summary)
      }
      Err(e) => {
        // The row wasn't written: don't leave the object behind.
        storage.delete_all(&state.http, &[key]).await;
        Err(e)
      }
    },
  ))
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

  const WEBP: &[u8] = b"RIFF\x10\x00\x00\x00WEBPVP8 ";
  const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0];
  const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR";
  const AVIF: &[u8] = b"\x00\x00\x00\x20ftypavif\x00\x00\x00\x00";
  const AVIS: &[u8] = b"\x00\x00\x00\x20ftypavis\x00\x00\x00\x00";
  const HEIC: &[u8] = b"\x00\x00\x00\x20ftypheic\x00\x00\x00\x00";
  const PDF: &[u8] = b"%PDF-1.7";

  #[test]
  fn images_are_recognised_by_their_bytes() {
    let cases: [(&[u8], &str, &str); 3] = [
      (WEBP, "image/webp", "webp"),
      (JPEG, "image/jpeg", "jpg"),
      (PNG, "image/png", "png"),
    ];
    for (bytes, mime, ext) in cases {
      for claimed in [mime, "", "application/octet-stream"] {
        for is_document in [false, true] {
          assert_eq!(
            kind_of(claimed, bytes, is_document),
            Some((mime, ext)),
            "{mime} sent as {claimed:?}"
          );
        }
      }
    }
    // Client converts these to WebP/JPEG/PNG before upload; server refuses raw bytes.
    assert_eq!(kind_of("image/avif", AVIF, false), None);
    assert_eq!(kind_of("image/avif", AVIS, false), None);
    assert_eq!(kind_of("image/gif", b"GIF89a\x01\x00", false), None);
    assert_eq!(kind_of("image/bmp", b"BM\x46\x00\x00\x00", false), None);
  }

  #[test]
  fn content_type_aliases_case_and_parameters() {
    let jpeg = Some(("image/jpeg", "jpg"));
    assert_eq!(kind_of("image/jpg", JPEG, false), jpeg);
    assert_eq!(kind_of("Image/JPEG; q=1", JPEG, false), jpeg);
    assert_eq!(kind_of("image/jpg", PNG, false), None);
  }

  #[test]
  fn pdfs_are_for_documents_only() {
    let pdf = Some(("application/pdf", "pdf"));
    for claimed in ["application/pdf", "", "application/octet-stream"] {
      assert_eq!(kind_of(claimed, PDF, true), pdf);
      assert_eq!(kind_of(claimed, PDF, false), None);
    }
  }

  #[test]
  fn other_types_are_refused() {
    // Claimed as something else than the bytes are.
    assert_eq!(kind_of("image/jpeg", WEBP, false), None);
    assert_eq!(kind_of("image/png", JPEG, false), None);
    assert_eq!(kind_of("text/html", PNG, true), None);
    assert_eq!(kind_of("image/png", PDF, true), None);
    assert_eq!(kind_of("application/pdf", JPEG, true), None);
    // Not a stored type, whatever it claims.
    assert_eq!(kind_of("image/png", b"<html>", true), None);
    assert_eq!(kind_of("", b"<svg xmlns=", true), None);
    assert_eq!(kind_of("", HEIC, true), None);
    // Too short to tell.
    assert_eq!(kind_of("image/webp", b"RIFF\x10\x00", false), None);
    assert_eq!(kind_of("", b"", true), None);
  }
}

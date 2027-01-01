//! Authentication via the shared Better Auth server (`PUBLIC_BETTER_AUTH_URL`).
//!
//! The session cookie belongs to the auth server and is shared across subdomains, so this app
//! keeps no user/session tables:
//!
//! - [`current_user`]: forwards the request's `Cookie` header to
//!   `GET {auth}/api/auth/get-session` (memoized per request). Banned users count as signed out.
//! - [`current_viewer`]: the user plus their access level here ([`Access`]): auth-server admins,
//!   or a `user_permissions` row (`adder` / `viewer`). Everyone else has no access.
//! - [`require_access`] / [`require_adder`] / [`require_withholder`] / [`require_admin`]: guards
//!   for every shard, procedure and form route.
//! - `GET /api/auth/google`: hands off to the auth server's Google sign-in flow (the only way to
//!   sign in), which returns to `/`, or to `/login?error=<code>`.
//! - `POST /api/auth/sign-out`: form post relayed to the auth server; its `Set-Cookie` headers
//!   are passed back to the browser.
//! - [`rename`] / [`sync_google`]: the user's own name and photo, changed on the auth server.
//!   [`account_page_url`] is their account page there.

use std::collections::HashMap;

use http::header::{COOKIE, HeaderValue, ORIGIN, SET_COOKIE};
use sea_orm::EntityTrait;
use serde::{Deserialize, Serialize};
use serde_json::json;
use topcoat::{
  Result,
  context::{Cx, context, memoize},
  router::{
    error::{SeeOther, forbidden, internal_server_error, see_other, unauthorized},
    query_params,
    request::{headers, original_uri},
    response::response_headers,
    route,
  },
};

use crate::entities::user_permissions;
use crate::features::lang::{Msg, Text};
use crate::state::AppState;
use crate::{msg, t};

/// Auth-server role with full access (the only one that can edit and approve records).
pub const ADMIN_ROLE: &str = "admin";

/// The signed-in user, as returned by the auth server's `get-session`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
  pub id: String,
  pub name: String,
  pub email: String,
  #[serde(default)]
  pub email_verified: bool,
  #[serde(default)]
  pub role: String,
  #[serde(default)]
  pub banned: Option<bool>,
  /// Photo URL (usually copied from Google).
  #[serde(default)]
  pub image: Option<String>,
}

impl User {
  /// The photo to show: only `https` URLs (plain `http` in local development).
  pub fn photo(&self) -> Option<&str> {
    self
      .image
      .as_deref()
      .filter(|url| url.starts_with("https://") || url.starts_with("http://localhost"))
  }
}

pub fn is_admin(user: &User) -> bool {
  user.role == ADMIN_ROLE
}

fn state(cx: &Cx) -> &AppState {
  context::<AppState>(cx)
}

fn auth_url(cx: &Cx, path: &str) -> String {
  format!("{}{path}", state(cx).config.auth_url)
}

fn request_cookie(cx: &Cx) -> Option<String> {
  headers(cx)
    .get(COOKIE)
    .and_then(|v| v.to_str().ok())
    .map(str::to_owned)
}

#[derive(Deserialize)]
struct SessionPayload {
  user: User,
}

/// The signed-in user, or `None` when signed out. Cached for the request.
#[memoize(as_ref)]
pub async fn current_user(cx: &Cx) -> Result<Option<User>> {
  let Some(cookie) = request_cookie(cx) else {
    return Ok(None);
  };
  let response = state(cx)
    .http
    .get(auth_url(cx, "/api/auth/get-session"))
    .header(COOKIE, cookie)
    .send()
    .await
    .and_then(|r| r.error_for_status())
    .map_err(|e| {
      eprintln!("auth server session lookup failed: {e}");
      internal_server_error(e)
    })?;
  // Better Auth answers `null` when there is no valid session.
  let payload: Option<SessionPayload> = response.json().await.map_err(|e| {
    eprintln!("invalid get-session response: {e}");
    internal_server_error(e)
  })?;
  Ok(
    payload
      .map(|p| p.user)
      .filter(|user| !user.banned.unwrap_or(false)),
  )
}

/// What a signed-in user may do here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
  /// Auth-server admin: everything, including edit, delete and approve.
  Admin,
  /// Can view, add and edit rent records (their additions and edits of approved
  /// records wait for an admin's approval).
  Adder,
  /// Can only view.
  Viewer,
}

impl Access {
  pub fn parse(role: &str) -> Option<Self> {
    match role {
      "adder" => Some(Self::Adder),
      "viewer" => Some(Self::Viewer),
      _ => None,
    }
  }

  pub fn slug(self) -> &'static str {
    match self {
      Self::Admin => "admin",
      Self::Adder => "adder",
      Self::Viewer => "viewer",
    }
  }

  pub fn label(self) -> Text<'static> {
    t!(access_role, role: self.slug())
  }

  pub fn is_admin(self) -> bool {
    self == Self::Admin
  }

  pub fn can_add(self) -> bool {
    matches!(self, Self::Admin | Self::Adder)
  }
}

/// A signed-in user with access to this app.
pub struct Viewer {
  pub user: User,
  pub access: Access,
  /// May record collected rent kept back: every admin, and adders an admin allowed.
  pub can_withhold: bool,
}

/// Who is looking at a page.
pub enum Gate<'a> {
  SignedOut,
  NoAccess(&'a User),
  Allowed(&'a Viewer),
}

/// The signed-in user with their access level, or `None` (signed out or no access). Cached
/// for the request.
#[memoize(as_ref)]
pub async fn current_viewer(cx: &Cx) -> Result<Option<Viewer>> {
  let Some(user) = current_user(cx).await?.as_ref() else {
    return Ok(None);
  };
  let viewer = |access, can_withhold| Viewer {
    user: user.clone(),
    access,
    can_withhold,
  };
  if is_admin(user) {
    return Ok(Some(viewer(Access::Admin, true)));
  }
  let row = user_permissions::Entity::find_by_id(user.id.clone())
    .one(&state(cx).db)
    .await
    .map_err(|e| {
      eprintln!("permission lookup failed: {e}");
      internal_server_error(e)
    })?;
  Ok(row.and_then(|row| {
    let access = Access::parse(&row.role)?;
    Some(viewer(access, access == Access::Adder && row.can_withhold))
  }))
}

/// Resolve the session for a page.
pub async fn gate(cx: &Cx) -> Result<Gate<'_>> {
  if let Some(viewer) = current_viewer(cx).await?.as_ref() {
    return Ok(Gate::Allowed(viewer));
  }
  Ok(match current_user(cx).await?.as_ref() {
    None => Gate::SignedOut,
    Some(user) => Gate::NoAccess(user),
  })
}

/// Guard for record data: 401 when signed out, 403 without access.
pub async fn require_access(cx: &Cx) -> Result<&Viewer> {
  if let Some(viewer) = current_viewer(cx).await?.as_ref() {
    return Ok(viewer);
  }
  if current_user(cx).await?.is_none() {
    return Err(unauthorized().into());
  }
  Err(forbidden().into())
}

/// Guard for adding records (admins and adders).
pub async fn require_adder(cx: &Cx) -> Result<&Viewer> {
  let viewer = require_access(cx).await?;
  if !viewer.access.can_add() {
    return Err(forbidden().into());
  }
  Ok(viewer)
}

/// Guard for recording collected rent kept back (admins, and adders allowed to).
/// Adders may only see and add their own entries: the caller checks that.
pub async fn require_withholder(cx: &Cx) -> Result<&Viewer> {
  let viewer = require_access(cx).await?;
  if !(viewer.access.is_admin() || (viewer.access == Access::Adder && viewer.can_withhold)) {
    return Err(forbidden().into());
  }
  Ok(viewer)
}

/// Guard for deleting and approving records (and admin-only edits).
pub async fn require_admin(cx: &Cx) -> Result<&Viewer> {
  let viewer = require_access(cx).await?;
  if !viewer.access.is_admin() {
    return Err(forbidden().into());
  }
  Ok(viewer)
}

/// Public origin of this request (`https://links.example.org`), as the browser
/// sees it. Vercel and local dev both send `Host`; Vercel adds
/// `X-Forwarded-Proto`.
pub fn public_origin(cx: &Cx) -> String {
  let headers = headers(cx);
  let header = |name: &str| {
    headers
      .get(name)
      .and_then(|v| v.to_str().ok())
      .map(|v| v.split(',').next().unwrap_or(v).trim().to_owned())
      .filter(|v| !v.is_empty())
  };
  let host = header("x-forwarded-host")
    .or_else(|| header("host"))
    .unwrap_or_else(|| "localhost".to_owned());
  let proto = header("x-forwarded-proto").unwrap_or_else(|| {
    if host.starts_with("localhost") || host.starts_with("127.0.0.1") {
      "http".to_owned()
    } else {
      "https".to_owned()
    }
  });
  format!("{proto}://{host}")
}

/// `a=1&b=2`, percent-encoded.
fn query(pairs: &[(&str, &str)]) -> String {
  let url = reqwest::Url::parse_with_params("http://localhost", pairs).expect("valid url");
  url.query().unwrap_or_default().to_owned()
}

/// The message for an `?error=` code (from the auth server's Google sign-in) in the
/// request's language.
pub fn error_message(cx: &Cx, code: &str) -> String {
  let code = code.to_lowercase();
  let kind = match code.as_str() {
    "access_denied" => "access_denied",
    _ => "other",
  };
  t!(auth_error, kind, text: code.replace('_', " "))
    .resolve(cx)
    .into_owned()
}

// ---------------------------------------------------------------------------
// Sign-in and sign-out (auth server)
// ---------------------------------------------------------------------------

/// Pass the auth server's `Set-Cookie` headers on to the browser.
fn relay_set_cookies(cx: &Cx, response: &reqwest::Response) {
  let out = response_headers(cx);
  for value in response.headers().get_all(SET_COOKIE) {
    if let Ok(value) = HeaderValue::from_bytes(value.as_bytes()) {
      out.append(SET_COOKIE, value);
    }
  }
}

/// `POST /api/auth/sign-out`: end the session on the auth server and go to the sign-in page.
#[route(POST "/api/auth/sign-out")]
pub async fn sign_out(cx: &Cx) -> Result<SeeOther> {
  let mut request = state(cx)
    .http
    .post(auth_url(cx, "/api/auth/sign-out"))
    .header(ORIGIN, public_origin(cx))
    .json(&json!({}));
  if let Some(cookie) = request_cookie(cx) {
    request = request.header(COOKIE, cookie);
  }
  match request.send().await {
    Ok(response) => relay_set_cookies(cx, &response),
    Err(e) => eprintln!("auth server sign-out failed: {e}"),
  }
  Ok(see_other("/login"))
}

#[query_params]
pub struct GoogleQuery {
  /// `1`: ask for Google's consent again, so the auth server can read the
  /// user's Google profile ([`SyncError::SignInAgain`]).
  consent: Option<String>,
}

/// `GET /api/auth/google`: Google sign-in on the auth server; it returns to `/` (on
/// failure to `/login?error=<code>`).
#[route(GET "/api/auth/google")]
pub async fn google(cx: &Cx) -> Result<SeeOther> {
  let origin = public_origin(cx);
  let (home, login) = (format!("{origin}/"), format!("{origin}/login"));
  let mut pairs = vec![
    ("callbackURL", home.as_str()),
    ("errorCallbackURL", login.as_str()),
  ];
  if let Ok(q) = query_params::<GoogleQuery>(cx)
    && q.consent.as_deref() == Some("1")
  {
    pairs.push(("consent", "1"));
  }
  let query = query(&pairs);
  Ok(see_other(auth_url(
    cx,
    &format!("/api/social/google?{query}"),
  )))
}

// ---------------------------------------------------------------------------
// The user's own profile (auth server)
// ---------------------------------------------------------------------------

/// The auth server's limit, in UTF-16 units.
pub const NAME_MAX: usize = 100;

/// The user's account page on the auth server, with a link back to this page.
pub fn account_page_url(cx: &Cx) -> String {
  let uri = original_uri(cx);
  let path = uri.path_and_query().map_or("/", |p| p.as_str());
  let back = format!("{}{path}", public_origin(cx));
  auth_url(cx, &format!("/?{}", query(&[("returnTo", &back)])))
}

/// Trimmed, or why the auth server would refuse it.
fn clean_name(raw: &str) -> std::result::Result<&str, Msg> {
  let name = raw.trim();
  if name.is_empty() {
    return Err(msg!(account_err_name_empty));
  }
  if name.encode_utf16().count() > NAME_MAX {
    return Err(msg!(account_err_name_long, max: NAME_MAX.to_string()));
  }
  Ok(name)
}

/// Change the signed-in user's name on the auth server.
///
/// The session cookie caches the name, so the response's cookies are passed on.
pub async fn rename(cx: &Cx, name: &str) -> std::result::Result<Msg, Msg> {
  let name = clean_name(name)?;
  let Some(cookie) = request_cookie(cx) else {
    return Err(msg!(auth_err_signed_out));
  };
  let response = state(cx)
    .http
    .post(auth_url(cx, "/api/auth/update-user"))
    .header(ORIGIN, public_origin(cx))
    .header(COOKIE, cookie)
    .json(&json!({ "name": name }))
    .send()
    .await
    .and_then(|r| r.error_for_status())
    .map_err(|e| {
      eprintln!("renaming the user failed: {e}");
      if e.status() == Some(http::StatusCode::UNAUTHORIZED) {
        msg!(auth_err_signed_out)
      } else {
        msg!(auth_err_unreachable)
      }
    })?;
  relay_set_cookies(cx, &response);
  Ok(msg!(account_name_saved))
}

/// Why [`sync_google`] failed.
pub enum SyncError {
  /// Google's permission has run out: sign in again with `consent=1`.
  SignInAgain,
  Other(Msg),
}

#[derive(Deserialize)]
struct AuthError {
  code: Option<String>,
}

/// Copy the signed-in user's `name` or `image` from their Google account.
pub async fn sync_google(cx: &Cx, field: &str) -> std::result::Result<Msg, SyncError> {
  let field = match field {
    "image" => "image",
    _ => "name",
  };
  let Some(cookie) = request_cookie(cx) else {
    return Err(SyncError::Other(msg!(auth_err_signed_out)));
  };
  let response = state(cx)
    .http
    .post(auth_url(cx, "/api/account/sync-profile"))
    .header(COOKIE, cookie)
    .json(&json!({ "provider": "google", "fields": [field] }))
    .send()
    .await
    .map_err(|e| {
      eprintln!("profile sync failed: {e}");
      SyncError::Other(msg!(auth_err_unreachable))
    })?;
  if response.status().is_success() {
    relay_set_cookies(cx, &response);
    return Ok(msg!(account_synced, field));
  }
  let status = response.status();
  let code = response
    .json::<AuthError>()
    .await
    .ok()
    .and_then(|e| e.code)
    .unwrap_or_default();
  Err(match code.as_str() {
    "REAUTH_REQUIRED" => SyncError::SignInAgain,
    "NOT_CONNECTED" => SyncError::Other(msg!(account_err_not_connected)),
    "FIELD_UNAVAILABLE" => SyncError::Other(msg!(account_err_no_field, field)),
    _ if status == http::StatusCode::UNAUTHORIZED => SyncError::Other(msg!(auth_err_signed_out)),
    _ => {
      eprintln!("profile sync failed: {status} {code}");
      SyncError::Other(msg!(auth_err_unreachable))
    }
  })
}

// ---------------------------------------------------------------------------
// Display names (auth server)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct NamesPayload {
  users: Vec<NameEntry>,
}

#[derive(Deserialize)]
struct NameEntry {
  id: String,
  name: String,
  #[serde(default)]
  username: Option<String>,
}

/// Public profile of an auth-server user.
#[derive(Clone, Debug)]
pub struct Profile {
  pub name: String,
  pub username: Option<String>,
}

/// Display names for auth-server user ids. See [`user_profiles`].
pub async fn user_names(cx: &Cx, ids: &[&str]) -> HashMap<String, String> {
  user_profiles(cx, ids)
    .await
    .into_iter()
    .map(|(id, p)| (id, p.name))
    .collect()
}

/// Names and usernames for auth-server user ids (forwards the caller's cookie to
/// `GET {auth}/api/users/names`). Cosmetic: on failure the map is empty and callers fall
/// back to something generic.
pub async fn user_profiles(cx: &Cx, ids: &[&str]) -> HashMap<String, Profile> {
  let mut unique: Vec<&str> = ids.to_vec();
  unique.sort_unstable();
  unique.dedup();
  let Some(cookie) = request_cookie(cx) else {
    return HashMap::new();
  };
  if unique.is_empty() {
    return HashMap::new();
  }
  let ids = query(&[("ids", &unique.join(","))]);
  let url = auth_url(cx, &format!("/api/users/names?{ids}"));
  let result = async {
    state(cx)
      .http
      .get(url)
      .header(COOKIE, cookie)
      .send()
      .await?
      .error_for_status()?
      .json::<NamesPayload>()
      .await
  }
  .await;
  match result {
    Ok(payload) => payload
      .users
      .into_iter()
      .map(|u| {
        (
          u.id,
          Profile {
            name: u.name,
            username: u.username,
          },
        )
      })
      .collect(),
    Err(e) => {
      eprintln!("user name lookup failed: {e}");
      HashMap::new()
    }
  }
}

// ---------------------------------------------------------------------------
// User search (auth server, admins only)
// ---------------------------------------------------------------------------

/// A user found by [`search_users`].
#[derive(Clone, Debug, Deserialize)]
pub struct FoundUser {
  pub id: String,
  pub name: String,
  pub email: String,
  #[serde(default)]
  pub username: Option<String>,
}

/// One page of [`search_users`] results.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct SearchPage {
  pub users: Vec<FoundUser>,
  pub total: u64,
}

/// What to search for (`POST {auth}/api/users/search`). Admins and banned users are
/// never returned.
#[derive(Serialize)]
pub struct UserSearch<'a> {
  /// Substring of name, email or username (case-insensitive).
  pub query: &'a str,
  /// Only these ids (`None`: any).
  #[serde(skip_serializing_if = "Option::is_none")]
  pub ids: Option<&'a [&'a str]>,
  /// Leave these ids out.
  pub exclude: &'a [&'a str],
  pub limit: u64,
  pub offset: u64,
}

/// Search the auth server's users as the signed-in admin (the caller's cookie is
/// forwarded; the auth server checks the admin role itself).
pub async fn search_users(
  cx: &Cx,
  search: &UserSearch<'_>,
) -> std::result::Result<SearchPage, Msg> {
  let Some(cookie) = request_cookie(cx) else {
    return Err(msg!(auth_err_signed_out));
  };
  let result = async {
    state(cx)
      .http
      .post(auth_url(cx, "/api/users/search"))
      .header(COOKIE, cookie)
      .json(search)
      .send()
      .await?
      .error_for_status()?
      .json::<SearchPage>()
      .await
  }
  .await;
  result.map_err(|e| {
    eprintln!("user search failed: {e}");
    msg!(auth_err_unreachable)
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn error_codes_read_as_text() {
    use crate::features::lang::{Lang, plain, test_cx};
    let cx = &test_cx(Lang::En);
    assert!(plain(error_message(cx, "access_denied")).contains("cancelled"));
    assert!(plain(error_message(cx, "STATE_MISMATCH")).contains("state mismatch"));
    let hi = &test_cx(Lang::Hi);
    assert!(!plain(error_message(hi, "access_denied")).contains("denied"));
  }

  #[test]
  fn names_are_trimmed_and_limited() {
    assert_eq!(clean_name("  Asha \n").ok(), Some("Asha"));
    assert!(clean_name("   ").is_err());
    assert!(clean_name(&"अ".repeat(NAME_MAX)).is_ok());
    assert!(clean_name(&"a".repeat(NAME_MAX + 1)).is_err());
  }

  #[test]
  fn session_user_parses() {
    let raw = r#"{"session":{},"user":{"id":"u1","name":"A","email":"a@b.c","emailVerified":true,"role":"admin","banned":false,"image":"javascript:x"}}"#;
    let SessionPayload { user } = serde_json::from_str(raw).unwrap();
    assert!(is_admin(&user));
    assert!(user.email_verified);
    assert!(user.photo().is_none());
    let none: Option<SessionPayload> = serde_json::from_str("null").unwrap();
    assert!(none.is_none());
  }
}

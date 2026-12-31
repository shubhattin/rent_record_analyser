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
//! - `POST /api/auth/sign-in` / `POST /api/auth/sign-out`: form posts relayed to the auth server;
//!   its `Set-Cookie` headers are passed back to the browser. Errors come back as
//!   `/login?error=<code>`.
//! - `GET /api/auth/google`: hands off to the auth server's Google sign-in flow, which
//!   returns to `/`.

use std::collections::HashMap;

use http::header::{COOKIE, HeaderValue, ORIGIN, SET_COOKIE};
use sea_orm::EntityTrait;
use serde::{Deserialize, Serialize};
use serde_json::json;
use topcoat::{
  Result,
  context::{Cx, context, memoize},
  cookie::{Cookies, SameSite, cookie_store, cookies, time::Duration},
  l10n::Translation,
  router::{
    content::Form,
    error::{SeeOther, forbidden, internal_server_error, see_other, unauthorized},
    request::headers,
    response::response_headers,
    route,
  },
};

use crate::entities::user_permissions;
use crate::features::lang::Msg;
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

  pub fn label(self) -> Translation<'static> {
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

/// `/login?error=<code>`: the sign-in screen shows the code as a message.
pub(crate) fn error_redirect(code: &str) -> SeeOther {
  see_other(format!("/login?{}", query(&[("error", code)])))
}

/// `a=1&b=2`, percent-encoded.
fn query(pairs: &[(&str, &str)]) -> String {
  let url = reqwest::Url::parse_with_params("http://localhost", pairs).expect("valid url");
  url.query().unwrap_or_default().to_owned()
}

/// The `?error=` codes with their own Hindi message; English shows every code
/// as text (`invalid_credentials` → "invalid credentials").
fn error_kind(code: &str) -> &'static str {
  match code {
    "too_many_attempts" => "too_many_attempts",
    "auth_unavailable" => "auth_unavailable",
    "email_not_verified" => "email_not_verified",
    "invalid_credentials"
    | "invalid_email_or_password"
    | "invalid_username_or_password"
    | "invalid_password"
    | "invalid_email"
    | "invalid_username"
    | "user_not_found"
    | "credential_account_not_found" => "invalid_credentials",
    _ => "other",
  }
}

/// The message for an `?error=` code in the request's language. In English it
/// is the code as lower-case words (`INVALID_USERNAME_OR_PASSWORD` → "invalid
/// username or password"); the screen capitalizes the first letter.
pub fn error_message(cx: &Cx, code: &str) -> String {
  let code = code.to_lowercase();
  let text = code.replace('_', " ");
  t!(auth_error, kind: error_kind(&code), text)
    .resolve(cx)
    .into_owned()
}

// ---------------------------------------------------------------------------
// Identifier prefill after a failed password sign-in
// ---------------------------------------------------------------------------

const IDENTIFIER_COOKIE: &str = "sign_in_email";

#[derive(Serialize, Deserialize)]
struct IdentifierPrefill(String);

fn prefill_jar(cx: &Cx) -> impl Cookies + '_ {
  cookies(cx)
    .default_path("/")
    .default_http_only(true)
    .default_same_site(SameSite::Lax)
    .default_max_age(Duration::minutes(5))
}

/// The email/username typed into the last failed sign-in, to refill the form.
pub fn email_prefill(cx: &Cx) -> String {
  match cookie_store::<IdentifierPrefill, _>(prefill_jar(cx), IDENTIFIER_COOKIE).parse() {
    Ok(Some(store)) => store.read().0.clone(),
    _ => String::new(),
  }
}

// ---------------------------------------------------------------------------
// Form routes (relayed to the auth server)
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

#[derive(Deserialize)]
struct AuthError {
  code: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SignInForm {
  /// Email address or username.
  email: String,
  password: String,
}

/// `POST /api/auth/sign-in` (form: `email` (email or username), `password`).
#[route(POST "/api/auth/sign-in")]
pub async fn sign_in(cx: &Cx, Form(form): Form<SignInForm>) -> Result<SeeOther> {
  let identifier = form.email.trim();
  // Passwords pasted from a chat often carry a trailing space or newline.
  let password = form.password.trim();
  let (path, body) = if identifier.contains('@') {
    (
      "/api/auth/sign-in/email",
      json!({ "email": identifier, "password": password }),
    )
  } else {
    (
      "/api/auth/sign-in/username",
      json!({ "username": identifier, "password": password }),
    )
  };
  let result = state(cx)
    .http
    .post(auth_url(cx, path))
    .header(ORIGIN, public_origin(cx))
    .json(&body)
    .send()
    .await;

  let prefill = cookie_store::<IdentifierPrefill, _>(prefill_jar(cx), IDENTIFIER_COOKIE);
  let code = match result {
    Ok(response) if response.status().is_success() => {
      relay_set_cookies(cx, &response);
      prefill.remove();
      return Ok(see_other("/"));
    }
    // The auth server allows a few sign-in attempts per 10 s; its 429 has no `code`.
    Ok(response) if response.status() == http::StatusCode::TOO_MANY_REQUESTS => {
      "too_many_attempts".to_owned()
    }
    Ok(response) => response
      .json::<AuthError>()
      .await
      .ok()
      .and_then(|e| e.code)
      .unwrap_or_else(|| "invalid_credentials".to_owned()),
    Err(e) => {
      eprintln!("auth server sign-in failed: {e}");
      "auth_unavailable".to_owned()
    }
  };
  let typed: String = identifier.chars().take(320).collect();
  if let Err(e) = prefill.set(IdentifierPrefill(typed)).commit() {
    eprintln!("could not store sign-in identifier: {e}");
  }
  Ok(error_redirect(&code))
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

/// Start `provider` sign-in on the auth server; it returns to `/` (on failure to
/// `/login?error=<code>`).
fn social_sign_in(cx: &Cx, provider: &str) -> SeeOther {
  let origin = public_origin(cx);
  let query = query(&[
    ("callbackURL", &format!("{origin}/")),
    ("errorCallbackURL", &format!("{origin}/login")),
  ]);
  see_other(auth_url(cx, &format!("/api/social/{provider}?{query}")))
}

/// `GET /api/auth/google`: Google sign-in via the auth server.
#[route(GET "/api/auth/google")]
pub async fn google(cx: &Cx) -> Result<SeeOther> {
  Ok(social_sign_in(cx, "google"))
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
    assert_eq!(
      plain(error_message(cx, "invalid_credentials")),
      "invalid credentials"
    );
    assert_eq!(
      plain(error_message(cx, "INVALID_USERNAME_OR_PASSWORD")),
      "invalid username or password"
    );
    assert!(error_message(cx, "too_many_attempts").contains("Wait 10 seconds"));
    let hi = &test_cx(Lang::Hi);
    assert!(!plain(error_message(hi, "invalid_credentials")).contains("invalid"));
  }

  #[test]
  fn session_user_parses() {
    let raw = r#"{"session":{},"user":{"id":"u1","name":"A","email":"a@b.c","emailVerified":true,"role":"admin","banned":false,"image":null}}"#;
    let SessionPayload { user } = serde_json::from_str(raw).unwrap();
    assert!(is_admin(&user));
    assert!(user.email_verified);
    let none: Option<SessionPayload> = serde_json::from_str("null").unwrap();
    assert!(none.is_none());
  }
}

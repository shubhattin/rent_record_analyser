//! Interface language (English, Hindi or Sanskrit), kept in the `lang` cookie.
//!
//! [`layer`] reads the cookie on every request (pages, shards, procedures, page
//! reruns) and puts the [`Lang`] and its [`Locale`] into the context, so `t!`
//! translates for that request. A missing cookie means English; an unknown value
//! also means English, and the response sets the cookie back to `en`.
//!
//! The cookie is not `HttpOnly`: the language menu
//! ([`lang_menu`](crate::components::app_header::lang_menu)) writes it in the
//! browser and then reruns the page in place, so switching keeps the URL and every
//! signal.

use std::borrow::Cow;
use std::fmt;
use std::sync::Arc;

use chrono::{Datelike, NaiveDate, Timelike};
use topcoat::{
  Result,
  context::{Cx, try_context},
  cookie::{Cookie, Cookies, SameSite, cookies, time::Duration},
  l10n::{Locale, Translation},
  router::{Body, LayerFuture, Next, response::Response},
};

use crate::features::records::{ordinal, parse_month};
use crate::{tr, tr_in};

/// The cookie's name.
pub const COOKIE: &str = "lang";

/// How long the browser keeps the choice (also used by the menu's script).
pub const MAX_AGE_DAYS: i64 = 365;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
  #[default]
  En,
  Hi,
  Sa,
}

impl Lang {
  pub const ALL: [Self; 3] = [Self::En, Self::Hi, Self::Sa];

  /// The cookie value and `<html lang>`.
  pub fn slug(self) -> &'static str {
    match self {
      Self::En => "en",
      Self::Hi => "hi",
      Self::Sa => "sa",
    }
  }

  /// The language's own name in its own script. The menu always shows these, so
  /// people can find their language whatever the page is in.
  pub fn endonym(self) -> &'static str {
    match self {
      Self::En => "English",
      Self::Hi => "हिंदी",
      Self::Sa => "संस्कृतम्",
    }
  }

  /// The letter on the menu row's tile.
  pub fn letter(self) -> &'static str {
    match self {
      Self::En => "A",
      Self::Hi => "अ",
      Self::Sa => "सं",
    }
  }

  pub fn locale(self) -> Locale {
    match self {
      Self::En => topcoat::l10n::locale!("en"),
      Self::Hi => topcoat::l10n::locale!("hi"),
      Self::Sa => topcoat::l10n::locale!("sa"),
    }
  }

  pub fn parse(raw: &str) -> Option<Self> {
    Self::ALL.into_iter().find(|lang| lang.slug() == raw)
  }
}

/// The request's language (English outside a request).
pub fn lang(cx: &Cx) -> Lang {
  try_context::<Lang>(cx).copied().unwrap_or_default()
}

/// Whether the request is in Hindi.
pub fn is_hindi(cx: &Cx) -> bool {
  lang(cx) == Lang::Hi
}

/// `lang=en`, as the browser would write it.
fn reset_cookie() -> Cookie<'static> {
  Cookie::build((COOKIE, Lang::En.slug()))
    .path("/")
    .same_site(SameSite::Lax)
    .max_age(Duration::days(MAX_AGE_DAYS))
    .build()
}

/// Reads the cookie and validates it, resetting an unknown value to English.
fn from_cookie(cx: &Cx) -> Lang {
  let jar = cookies(cx);
  let Some(cookie) = jar.get(COOKIE) else {
    return Lang::En;
  };
  match Lang::parse(cookie.value()) {
    Some(lang) => lang,
    None => {
      jar.add(reset_cookie());
      Lang::En
    }
  }
}

/// Adds the request's [`Lang`] and [`Locale`] to the context.
///
/// Registered at `/` before the [`CookieLayer`](topcoat::cookie::CookieLayer),
/// which then wraps it and writes the reset cookie.
pub fn layer<'a>(cx: &'a Cx, body: Body, next: Next<'a>) -> LayerFuture<'a> {
  Box::pin(async move {
    let lang = from_cookie(cx);
    let cx = cx.with(lang.locale()).with(lang);
    let response: Result<Response> = next.run(&cx, body).await;
    response
  })
}

// ---------------------------------------------------------------------------
// Messages from server logic
// ---------------------------------------------------------------------------

/// A user-facing message made by server logic (an error, or what a write did),
/// translated only where it is shown, with [`Msg::text`]. Make one with
/// [`msg!`](crate::msg) (its arguments must be owned: `String`, numbers), or
/// with [`Msg::new`] when it contains other messages.
#[derive(Clone)]
pub struct Msg(Arc<dyn Fn(&Locale) -> String + Send + Sync>);

impl Msg {
  /// A message written by `text` for a locale, such as one that lists other
  /// messages ([`Msg::in_locale`] them inside).
  pub fn new(text: impl Fn(&Locale) -> String + Send + Sync + 'static) -> Self {
    Self(Arc::new(text))
  }

  /// The message in the request's language.
  pub fn text(&self, cx: &Cx) -> String {
    match try_context::<Locale>(cx) {
      Some(locale) => self.in_locale(locale),
      None => self.in_locale(&Lang::En.locale()),
    }
  }

  pub fn in_locale(&self, locale: &Locale) -> String {
    (self.0)(locale)
  }

  /// The message in English (logs, tests).
  pub fn english(&self) -> String {
    self.in_locale(&Lang::En.locale())
  }

  /// `parts` joined with `, `.
  pub fn join(parts: Vec<Msg>) -> Msg {
    Msg::new(move |locale| {
      parts
        .iter()
        .map(|part| part.in_locale(locale))
        .collect::<Vec<_>>()
        .join(", ")
    })
  }
}

/// Replaces Devanagari digits (`०`–`९`, which CLDR emits for `sa` numbers) with
/// Latin digits (`0`–`9`), borrowing unchanged when none are present.
fn latin_digits(text: Cow<'static, str>) -> Cow<'static, str> {
  if !text.chars().any(|c| ('\u{0966}'..='\u{096F}').contains(&c)) {
    return text;
  }
  Cow::Owned(
    text
      .chars()
      .map(|c| match c {
        '\u{0966}'..='\u{096F}' => char::from(b'0' + (c as u32 - 0x0966) as u8),
        _ => c,
      })
      .collect(),
  )
}

/// Wrapper around [`Translation`] that normalizes numbers to Latin digits.
#[derive(Clone)]
pub struct Text<'a>(pub Translation<'a>);

impl Text<'_> {
  pub fn resolve(&self, cx: &Cx) -> Cow<'static, str> {
    latin_digits(self.0.resolve(cx))
  }

  pub fn resolve_in(&self, locale: &Locale) -> Cow<'static, str> {
    latin_digits(self.0.resolve_in(locale))
  }

  fn push(&self, cx: &Cx, parts: &mut topcoat::view::PartsWriter<'_>) {
    match self.resolve(cx) {
      Cow::Borrowed(text) => parts.push_static_str(text),
      Cow::Owned(text) => parts.push_string(text),
    };
  }
}

impl topcoat::view::NodeViewParts for Text<'_> {
  fn into_view_parts(self, cx: &Cx, parts: &mut topcoat::view::PartsWriter<'_>) {
    self.push(cx, parts);
  }
}

impl topcoat::view::AttributeValueViewParts for Text<'_> {
  fn attribute_present(&self) -> bool {
    true
  }

  fn into_view_parts(self, cx: &Cx, parts: &mut topcoat::view::PartsWriter<'_>) {
    self.push(cx, parts);
  }
}

impl From<Text<'static>> for Msg {
  fn from(text: Text<'static>) -> Self {
    Self::new(move |locale| plain(text.resolve_in(locale)))
  }
}

impl fmt::Debug for Msg {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "Msg({:?})", self.english())
  }
}

impl fmt::Display for Msg {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.english())
  }
}

/// Compares the English text (tests).
impl PartialEq for Msg {
  fn eq(&self, other: &Self) -> bool {
    self.english() == other.english()
  }
}

/// Compares the English text (tests).
impl PartialEq<&str> for Msg {
  fn eq(&self, other: &&str) -> bool {
    self.english() == *other
  }
}

/// Shows the message as text in the request's language.
impl topcoat::view::NodeViewParts for &Msg {
  fn into_view_parts(self, cx: &Cx, parts: &mut topcoat::view::PartsWriter<'_>) {
    parts.push_string(self.text(cx));
  }
}

impl topcoat::view::NodeViewParts for Msg {
  fn into_view_parts(self, cx: &Cx, parts: &mut topcoat::view::PartsWriter<'_>) {
    parts.push_string(self.text(cx));
  }
}

/// A procedure's result from a write that returns what it did: both sides as
/// text in the request's language.
pub fn shown(
  cx: &Cx,
  result: std::result::Result<Msg, Msg>,
) -> std::result::Result<String, String> {
  match result {
    Ok(done) => Ok(done.text(cx)),
    Err(error) => Err(error.text(cx)),
  }
}

/// Like [`shown`] for results whose success value is not a message.
pub fn shown_err<T>(
  cx: &Cx,
  result: std::result::Result<T, Msg>,
) -> std::result::Result<T, String> {
  result.map_err(|error| error.text(cx))
}

// ---------------------------------------------------------------------------
// Dates in the request's language. The English-only helpers in
// `features::records` (`month_label`, `date_label`, …) stay for text that is
// stored, such as activity summaries.
// ---------------------------------------------------------------------------

/// `3` → `March` / `मार्च`.
pub fn month_name(cx: &Cx, month: u32) -> String {
  tr!(cx, month_name, month)
}

/// `3` → `Mar` / `मार्च`.
pub fn month_abbr(cx: &Cx, month: u32) -> String {
  tr!(cx, month_abbr, month)
}

/// `2026-03` → `March 2026`; the input unchanged if it is not a month.
pub fn month_label(cx: &Cx, raw: &str) -> String {
  match parse_month(raw) {
    Some((year, month)) => tr!(cx, month_year, month, year: year.to_string()),
    None => raw.to_owned(),
  }
}

/// [`month_label`] for `lang`, where there is no request context (the Rust
/// side of a runtime expression).
pub fn month_label_in(lang: &str, raw: &str) -> String {
  let lang = Lang::parse(lang).unwrap_or_default();
  match parse_month(raw) {
    Some((year, month)) => tr_in!(&lang.locale(), month_year, month, year: year.to_string()),
    None => raw.to_owned(),
  }
}

/// The browser locale for `Intl` formatting in runtime expressions.
pub fn intl_locale(cx: &Cx) -> &'static str {
  match lang(cx) {
    Lang::En => "en-IN",
    Lang::Hi => "hi-IN",
    Lang::Sa => "sa-IN-u-nu-latn",
  }
}

/// `2026-03` → `Mar 2026`; the input unchanged if it is not a month.
pub fn short_month_label(cx: &Cx, raw: &str) -> String {
  match parse_month(raw) {
    Some((year, month)) => tr!(cx, month_abbr_year, month, year: year.to_string()),
    None => raw.to_owned(),
  }
}

/// `5 Mar 2026`.
pub fn date_label(cx: &Cx, date: NaiveDate) -> String {
  tr!(
    cx,
    date_short,
    day: date.day(),
    month: date.month(),
    year: date.year().to_string(),
  )
}

/// `4:58 PM` / `अपराह्न 4:58`.
pub fn time_label(cx: &Cx, time: impl Timelike) -> String {
  let (pm, hour) = time.hour12();
  tr!(
    cx,
    time_short,
    half: if pm { "pm" } else { "am" },
    hour,
    minute: format!("{:02}", time.minute()),
  )
}

/// `5th Mar` / `5 मार्च`.
pub fn day_label(cx: &Cx, date: NaiveDate) -> String {
  tr!(
    cx,
    day_month,
    day: date.day(),
    ordinal: ordinal(date.day()),
    month: date.month(),
  )
}

/// Text without Fluent's bidi isolation marks (U+2068 / U+2069), which wrap every
/// variable in a translation. They are invisible, but `Room 03` with them no longer
/// contains `room 03`; neither language is right-to-left, so nothing is lost.
pub fn plain(text: impl AsRef<str>) -> String {
  text.as_ref().replace(['\u{2068}', '\u{2069}'], "")
}

/// A context in `lang`, for tests.
#[cfg(test)]
pub fn test_cx(lang: Lang) -> Cx {
  Cx::new().with(lang.locale()).with(lang)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn parses_only_known_slugs() {
    assert_eq!(Lang::parse("en"), Some(Lang::En));
    assert_eq!(Lang::parse("hi"), Some(Lang::Hi));
    assert_eq!(Lang::parse("sa"), Some(Lang::Sa));
    assert_eq!(Lang::parse("HI"), None);
    assert_eq!(Lang::parse("SA"), None);
    assert_eq!(Lang::parse("fr"), None);
    assert_eq!(Lang::parse(""), None);
  }

  #[test]
  fn outside_a_request_is_english() {
    assert_eq!(lang(&Cx::new()), Lang::En);
  }

  /// Topcoat shows the key of a message its language lacks, so all languages must
  /// have the same files, messages and attributes.
  #[test]
  fn all_languages_have_the_same_messages() {
    use std::path::Path;

    fn collect(root: &Path, dir: &Path, found: &mut Vec<String>) {
      for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
          collect(root, &path, found);
          continue;
        }
        let file = path.strip_prefix(root).unwrap().display().to_string();
        let mut message = String::new();
        for line in std::fs::read_to_string(&path).unwrap().lines() {
          let Some((id, _)) = line.split_once(" =") else {
            continue;
          };
          if id.starts_with(|c: char| c.is_ascii_lowercase()) {
            message = id.to_owned();
            found.push(format!("{file}: {id}"));
          } else if let Some(attribute) = id.strip_prefix("    .") {
            found.push(format!("{file}: {message}.{attribute}"));
          }
        }
      }
    }

    let [en, hi, sa] = Lang::ALL.map(|lang| {
      let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("l10n")
        .join(lang.slug());
      let mut found = Vec::new();
      collect(&root, &root, &mut found);
      found.sort_unstable();
      found
    });
    assert!(en.len() > 500);
    assert_eq!(en, hi);
    assert_eq!(en, sa);
  }

  #[test]
  fn dates_in_all_languages() {
    let en = &test_cx(Lang::En);
    let hi = &test_cx(Lang::Hi);
    let sa = &test_cx(Lang::Sa);
    let date = NaiveDate::from_ymd_opt(2026, 3, 5).unwrap();
    assert_eq!(plain(month_label(en, "2026-03")), "March 2026");
    assert_eq!(plain(month_label(hi, "2026-03")), "मार्च 2026");
    assert_eq!(plain(month_label(sa, "2026-03")), "मार्च 2026");
    assert_eq!(plain(short_month_label(en, "2026-11")), "Nov 2026");
    assert_eq!(plain(date_label(en, date)), "5 Mar 2026");
    assert_eq!(plain(day_label(en, date)), "5th Mar");
    assert_eq!(plain(day_label(hi, date)), "5 मार्च");
    assert_eq!(plain(day_label(sa, date)), "5 मार्च");
    assert_eq!(month_label(en, "soon"), "soon");
  }
}

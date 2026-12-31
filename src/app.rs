//! Module-routed pages. `module_router!()` maps this module to `/`:
//!
//! - `/`: the ledger ([`home`]); needs access, otherwise redirects to `/login`
//! - `/login`: sign-in / no-access screen ([`login`])
//! - `/rooms`: rooms, renters and documents ([`rooms`])
//! - `/users`: manage user access, admins only ([`users`])
//! - `/audit`: who changed what, admins only ([`audit`])
//!
//! Form routes (`/api/auth/*`, `/api/theme`), shards and procedures live in
//! [`crate::features`] / [`crate::views`] and are registered by `.discover()`.

pub mod audit;
pub mod login;
pub mod rooms;
pub mod users;

use std::path::PathBuf;
use std::sync::Arc;

use topcoat::{
  Result,
  asset::{AssetBundle, RouterBuilderAssetExt, asset},
  context::Cx,
  cookie::CookieLayer,
  router::{
    LayerFn, Router, RouterBuilderDiscoverExt, Slot, error::redirect, layout, module_router, page,
    query_params,
  },
  runtime::RuntimeLayer,
  tailwind,
  view::{View, view},
};

use crate::features::auth::{Gate, gate};
use crate::features::lang::lang;
use crate::features::theme::theme;
use crate::state::AppState;
use crate::utils::config::EnvConfig;
use crate::views::home::{TABS, home_view};

/// Where the Topcoat asset bundle (CSS, runtime script) lives at runtime.
pub enum AssetSource {
  /// `assets/` next to the executable (`topcoat dev`, `topcoat asset bundle`).
  NextToExecutable,
  /// A bundle directory, resolved against the executable's directory first and
  /// then the working directory (Vercel ships it via `includeFiles`).
  Directory(&'static str),
}

impl AssetSource {
  fn load(self) -> AssetBundle {
    match self {
      Self::NextToExecutable => AssetBundle::load().expect("asset bundle next to the executable"),
      Self::Directory(dir) => {
        let exe_dir = std::env::current_exe()
          .ok()
          .and_then(|p| p.parent().map(|p| p.join(dir)));
        for candidate in exe_dir.into_iter().chain([PathBuf::from(dir)]) {
          if candidate.join("manifest.toml").is_file() {
            return AssetBundle::load_dir(&candidate).expect("load asset bundle");
          }
        }
        panic!("asset bundle `{dir}` not found (run build.sh / topcoat asset bundle)");
      }
    }
  }
}

/// Load env, validate config and connect to Postgres.
pub async fn init_state() -> std::result::Result<AppState, String> {
  let _ = dotenvy::dotenv();
  let _ = dotenvy::from_filename(".env.local");

  let config = EnvConfig::from_env()?;
  let database_url = std::env::var("PG_DATABASE_URL")
    .map_err(|_| "PG_DATABASE_URL must be set: missing environment variable".to_owned())?;
  let db = crate::utils::db::connect(&database_url)
    .await
    .map_err(|e| format!("failed to connect to database: {e}"))?;

  Ok(AppState {
    db,
    config: Arc::new(config),
    http: reqwest::Client::new(),
  })
}

/// The application router.
pub fn router(state: AppState, assets: AssetSource) -> Router {
  module_router!()
    .discover()
    .with(state)
    .assets(assets.load())
    // Same path as the cookie layer and registered before it, so it runs inside
    // it: it reads (and may reset) the `lang` cookie.
    .layer(LayerFn::new(Some("/"), crate::features::lang::layer))
    .layer(CookieLayer::new())
    // Register the runtime after the application layers so reruns use them too.
    .layer(RuntimeLayer::new())
    .build()
}

/// iOS / iPadOS logical screen dimensions `(device-width, device-height, dpr)`
/// for `apple-touch-startup-image` (emitted for both portrait and landscape).
/// iOS keeps `device-width`/`device-height` in portrait order even in landscape;
/// only `orientation` and the image pixel dimensions swap.
const IOS_SPLASH_DEVICES: &[(u32, u32, u32)] = &[
  // iPhones (17/16/Air down to SE)
  (440, 956, 3),
  (420, 912, 3),
  (402, 874, 3),
  (430, 932, 3),
  (393, 852, 3),
  (428, 926, 3),
  (390, 844, 3),
  (375, 812, 3),
  (414, 896, 3),
  (414, 896, 2),
  (414, 736, 3),
  (375, 667, 2),
  (320, 568, 2),
  // iPads (Pro 13"/12.9"/11"/10.5", Air, standard, mini)
  (1032, 1376, 2),
  (1024, 1366, 2),
  (834, 1210, 2),
  (834, 1194, 2),
  (820, 1180, 2),
  (834, 1112, 2),
  (810, 1080, 2),
  (744, 1133, 2),
  (768, 1024, 2),
];

/// Cache-bust version query appended to PWA manifest, icons and splash assets.
const PWA_ASSET_VERSION: &str = "v=2";

fn ios_splash_links() -> Vec<(String, String)> {
  let mut links = Vec::with_capacity(IOS_SPLASH_DEVICES.len() * 2);
  for &(dw, dh, dpr) in IOS_SPLASH_DEVICES {
    let pw = dw * dpr;
    let ph = dh * dpr;
    links.push((
      format!("/img/splash/splash_{pw}x{ph}.png?{PWA_ASSET_VERSION}"),
      format!(
        "(device-width: {dw}px) and (device-height: {dh}px) and (-webkit-device-pixel-ratio: {dpr}) and (orientation: portrait)"
      ),
    ));
    links.push((
      format!("/img/splash/splash_{ph}x{pw}.png?{PWA_ASSET_VERSION}"),
      format!(
        "(device-width: {dw}px) and (device-height: {dh}px) and (-webkit-device-pixel-ratio: {dpr}) and (orientation: landscape)"
      ),
    ));
  }
  links
}

#[layout]
async fn root(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
  let theme = theme(cx);
  let lang = lang(cx);
  let splash_links = ios_splash_links();
  Ok(view! {
    <!DOCTYPE html>
    <html lang=(lang.slug()) class=(theme.html_class()) style=(theme.color_scheme())>
        <head>
            <meta charset="utf-8">
            <meta name="viewport" content="width=device-width, initial-scale=1">
            <meta name="robots" content="noindex">
            <meta
                name="description"
                content="Rent record: payments, electricity bills and trends"
            >
            <title>"Rent Record"</title>
            <link rel="icon" href="/favicon.ico?v=2" sizes="48x48">
            <link rel="icon" href="/favicon.svg?v=2" type="image/svg+xml">
            <link rel="manifest" href="/manifest.json?v=2">
            <link
                rel="apple-touch-icon"
                sizes="180x180"
                href="/img/apple-touch-icon.png?v=2"
            >
            <meta name="apple-mobile-web-app-capable" content="yes">
            <meta
                name="apple-mobile-web-app-status-bar-style"
                content="black-translucent"
            >
            <meta name="mobile-web-app-capable" content="yes">
            <meta name="apple-mobile-web-app-title" content="Rent">
            <meta
                name="theme-color"
                content="#fbf8f3"
                media="(prefers-color-scheme: light)"
            >
            <meta
                name="theme-color"
                content="#1c1917"
                media="(prefers-color-scheme: dark)"
            >
            for (href, media) in &splash_links {
                <link rel="apple-touch-startup-image" href=(href) media=(media)>
            }
            // Solar Dusk theme fonts (styles.css `--font-sans` / `--font-mono`),
            // plus Devanagari for Hindi: only the Devanagari subset is fetched,
            // and only on pages that show it.
            <link rel="preconnect" href="https://fonts.googleapis.com">
            <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="">
            <link
                rel="stylesheet"
                href="https://fonts.googleapis.com/css2?family=Oxanium:wght@400;500;600;700&family=Fira+Code:wght@400;500&family=Noto+Serif+Devanagari:wght@400..700&family=Noto+Sans+Devanagari:wght@400..600&display=swap"
            >
            <link rel="stylesheet" href=(tailwind::stylesheet!())>
            // PWA install prompt (Chromium `beforeinstallprompt`, iOS steps).
            <script src=(asset!("../assets/pwa.js"))></script>
            topcoat::runtime::script()
            topcoat::dev::script()
        </head>
        <body class="min-h-svh antialiased">(slot)</body>
    </html>
})
}

#[query_params]
pub struct HomeQuery {
  /// Initially selected tab, one of [`TABS`].
  tab: Option<String>,
}

/// `/`: the ledger. Without access it sends the browser to `/login`; an unknown
/// `tab` goes to the first one.
#[page]
pub async fn home(cx: &Cx) -> Result<impl View> {
  let Gate::Allowed(viewer) = gate(cx).await? else {
    return Err(redirect("/login").into());
  };
  let tab = match query_params::<HomeQuery>(cx) {
    Ok(q) => q.tab.as_deref().unwrap_or("monthly"),
    Err(_) => return Err(redirect("/?tab=monthly").into()),
  };
  if !TABS.iter().any(|(value, _)| *value == tab) {
    return Err(redirect("/?tab=monthly").into());
  }
  Ok(view! { home_view(viewer: viewer, initial_tab: tab) })
}

#[cfg(test)]
mod tests {
  use std::path::Path;

  use super::ios_splash_links;

  #[test]
  fn pwa_icons_and_splash_assets_exist() {
    let public = Path::new(env!("CARGO_MANIFEST_DIR")).join("public");

    for rel in [
      "favicon.ico",
      "favicon.svg",
      "manifest.json",
      "img/apple-touch-icon.png",
      "img/icon_128.png",
      "img/icon_192.png",
      "img/icon_512.png",
      "img/icon_maskable_192.png",
      "img/icon_maskable_512.png",
    ] {
      assert!(public.join(rel).is_file(), "missing PWA asset: {rel}");
    }

    let manifest: serde_json::Value =
      serde_json::from_str(&std::fs::read_to_string(public.join("manifest.json")).unwrap())
        .unwrap();
    let icons = manifest["icons"].as_array().unwrap();
    assert!(icons.iter().any(|i| i["purpose"] == "any"));
    assert!(icons.iter().any(|i| i["purpose"] == "maskable"));
    for icon in icons {
      let src = icon["src"]
        .as_str()
        .unwrap()
        .split('?')
        .next()
        .unwrap()
        .trim_start_matches('/');
      assert!(public.join(src).is_file(), "missing manifest icon: {src}");
    }

    let splash = ios_splash_links();
    assert!(!splash.is_empty());
    for (href, media) in &splash {
      let rel = href.split('?').next().unwrap().trim_start_matches('/');
      assert!(public.join(rel).is_file(), "missing splash asset: {rel}");
      assert!(
        media.contains("orientation: portrait") || media.contains("orientation: landscape"),
        "splash media missing orientation: {media}"
      );
    }
  }
}

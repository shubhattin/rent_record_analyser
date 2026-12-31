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
    Router, RouterBuilderDiscoverExt, Slot, error::redirect, layout, module_router, page,
    query_params,
  },
  runtime::RuntimeLayer,
  tailwind,
  view::{View, view},
};

use crate::features::auth::{Gate, gate};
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
    .layer(CookieLayer::new())
    // Register the runtime after the application layers so reruns use them too.
    .layer(RuntimeLayer::new())
    .build()
}

#[layout]
async fn root(cx: &Cx, slot: Slot<'_>) -> Result<impl View> {
  let theme = theme(cx);
  Ok(view! {
    <!DOCTYPE html>
    <html lang="en" class=(theme.html_class()) style=(theme.color_scheme())>
        <head>
            <meta charset="utf-8">
            <meta name="viewport" content="width=device-width, initial-scale=1">
            <meta name="robots" content="noindex">
            <meta
                name="description"
                content="Rent record: payments, electricity bills and trends"
            >
            <title>"Rent Record"</title>
            <link rel="icon" href="/favicon.ico">
            <link rel="manifest" href="/manifest.json">
            <link rel="apple-touch-icon" href="/img/icon_192.png">
            <meta name="apple-mobile-web-app-capable" content="yes">
            <meta name="mobile-web-app-capable" content="yes">
            <meta name="apple-mobile-web-app-title" content="Rent">
            <meta name="theme-color" content="#2b2523">
            // Solar Dusk theme fonts (styles.css `--font-sans` / `--font-mono`).
            <link rel="preconnect" href="https://fonts.googleapis.com">
            <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="">
            <link
                rel="stylesheet"
                href="https://fonts.googleapis.com/css2?family=Oxanium:wght@400;500;600;700&family=Fira+Code:wght@400;500&display=swap"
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
  if !TABS.iter().any(|(value, _, _)| *value == tab) {
    return Err(redirect("/?tab=monthly").into());
  }
  Ok(view! { home_view(viewer: viewer, initial_tab: tab) })
}

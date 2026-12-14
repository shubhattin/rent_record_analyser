//! Local server. Run with `topcoat dev` (rebuilds, bundles assets, reloads), or
//! `topcoat asset bundle --bin main && cargo run --bin main`.
//!
//! Listens on `HOST`/`PORT` (default `127.0.0.1:5780`).

use rent_record::AssetSource;

#[tokio::main]
async fn main() {
  let state = match rent_record::init_state().await {
    Ok(state) => state,
    Err(e) => {
      eprintln!("startup failed: {e}");
      std::process::exit(1);
    }
  };
  if std::env::var_os("PORT").is_none() {
    // SAFETY: single-threaded at this point (before the server starts).
    unsafe { std::env::set_var("PORT", "5780") };
  }
  let router = rent_record::router(state, AssetSource::NextToExecutable);
  topcoat::start(router).await.unwrap();
}

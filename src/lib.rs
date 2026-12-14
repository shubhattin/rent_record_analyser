//! rent_record: a small rent ledger (payments, electricity bills, approvals),
//! one Topcoat app.
//!
//! - [`app`]: the module-routed pages (`/`, `/login`).
//! - [`features`]: server-side logic (auth, records, theme) and form routes.
//! - [`views`]: page bodies, their shards (server-rendered sections that
//!   re-render on their own) and procedures.
//! - [`components`]: Topcoat UI components plus app-specific ones.
//! - [`entities`] / [`utils`]: SeaORM models and infrastructure (DB, config).

pub mod app;
pub mod components;
pub mod entities;
pub mod features;
pub mod state;
pub mod utils;
pub mod views;

pub use app::{AssetSource, init_state, router};

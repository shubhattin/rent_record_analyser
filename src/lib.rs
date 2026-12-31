//! rent_record: a small rent ledger (payments, electricity bills, approvals),
//! one Topcoat app.
//!
//! - [`app`]: the module-routed pages (`/`, `/login`).
//! - [`features`]: server-side logic (auth, records, theme, language) and form routes.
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

// English and Hindi interface text (`l10n/en/**`, `l10n/hi/**`, same file names
// in both). Creates `crate::t!`; the request's language comes from
// `features::lang::layer`.
topcoat::l10n::fluent::messages!(pub(crate) "l10n/{locale}/**/*.ftl");

/// `t!` resolved in `cx`'s language, as a `String`: for text passed as `&str`
/// props, procedure results and errors, or captured by `$(…)` expressions. Without
/// Fluent's isolation marks ([`plain`](features::lang::plain)), so it can be searched.
macro_rules! tr {
  ($cx:expr, $($message:tt)*) => {
    $crate::features::lang::plain($crate::t!($($message)*).resolve($cx))
  };
}
pub(crate) use tr;

/// A [`Msg`](features::lang::Msg) from a `t!` message: `msg!(key, arg: value)`.
macro_rules! msg {
  ($($message:tt)*) => {
    $crate::features::lang::Msg::from($crate::t!($($message)*))
  };
}
pub(crate) use msg;

/// `t!` resolved in `locale`, as a `String`: inside [`Msg::new`](features::lang::Msg::new).
macro_rules! tr_in {
  ($locale:expr, $($message:tt)*) => {
    $crate::features::lang::plain($crate::t!($($message)*).resolve_in($locale))
  };
}
pub(crate) use tr_in;

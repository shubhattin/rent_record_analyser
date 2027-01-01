//! Topcoat UI components (copied in by `topcoat ui add`, tracked in
//! `components.toml`; focus styles changed to shadcn's border + ring) plus app
//! components.

pub mod accordion;
pub mod badge;
pub mod button;
pub mod dialog;
pub mod dropdown_menu;
pub mod floating;
pub mod input;
pub mod label;
pub mod popover;
pub mod separator;
pub mod table;
pub mod tabs;

// App-specific components (not from the Topcoat UI registry).
pub mod account_menu;
pub mod app_header;
pub mod auth_screens;
pub mod charts;
pub mod empty;
pub mod form_dialog;
pub mod pwa_install;
pub mod segments;
pub mod toast;

//! The ledger page body (`/`): top bar, three tabs (Monthly, Records, Trends),
//! and above them a row of compact stats with, for admins and adders, the add
//! button.
//!
//! Data flow: every section that shows records is a **shard** (rendered on the
//! server, re-rendered on its own when the signals it reads change). They all
//! read `version`; after a write succeeds the browser bumps it, so each shard
//! re-renders with fresh data. Tab switching is a browser-only signal.

use topcoat::{
  Result,
  context::Cx,
  icon::{IconData, icon, iconify::iconify_icon},
  router::query_params,
  runtime::{Event, signal},
  view::{View, attributes, component, view},
};

use crate::components::app_header::app_header;
use crate::components::pwa_install::pwa_install;
use crate::components::tabs::{tabs, tabs_content, tabs_list, tabs_trigger};
use crate::components::toast::{Toast, toaster};
use crate::features::auth::Viewer;
use crate::views::add_record::add_record;
use crate::views::charts::trends_panel;
use crate::views::overview::{overview_panel, summary_strip, summary_tiles};
use crate::views::records_table::records_panel;
use crate::views::users::users_panel;

/// The tabs: query value, label, icon. `users` is shown to admins only.
const TABS: [(&str, &str, IconData); 4] = [
  ("monthly", "Monthly", iconify_icon!("lucide:calendar-days")),
  (
    "records",
    "Records",
    iconify_icon!("lucide:table-properties"),
  ),
  ("trends", "Trends", iconify_icon!("lucide:chart-column-big")),
  ("users", "Users", iconify_icon!("lucide:users")),
];

#[query_params]
pub struct HomeQuery {
  /// Initially selected tab (`monthly`, `records`, `trends`).
  tab: Option<String>,
}

#[component]
pub async fn home_view(cx: &Cx, viewer: &Viewer) -> Result<impl View> {
  let can_add = viewer.access.can_add();
  let is_admin = viewer.access.is_admin();
  let tabs: Vec<(&str, &str, IconData)> = TABS
    .into_iter()
    .filter(|(value, _, _)| is_admin || *value != "users")
    .collect();
  let initial_tab = match query_params::<HomeQuery>(cx) {
    Ok(q) => q
      .tab
      .as_deref()
      .filter(|t| tabs.iter().any(|(v, _, _)| v == t))
      .unwrap_or("monthly")
      .to_owned(),
    Err(_) => "monthly".to_owned(),
  };
  let tab = signal(cx, move || initial_tab);
  let version = signal(cx, || 0usize);
  let toast = signal(cx, Toast::default);

  Ok(view! {
    <div class="app-backdrop flex min-h-svh flex-col bg-background text-foreground">
        app_header(viewer: viewer)
        <main
            class="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-4 px-4 pt-5 pb-12"
        >
            // Stats and the add button. The add dialog must not sit inside a
            // transformed wrapper (styles.css); this row has none.
            <div class="flex items-stretch gap-2">
                summary_strip(version: version.clone())
                if can_add {
                    add_record(version: &version, toast: &toast, is_admin: is_admin)
                }
            </div>
            tabs(
                attrs: attributes! { class="fade-in gap-5" },
                <div class="flex items-center justify-between gap-3">
                    <div class="overflow-x-auto">
                        tabs_list(
                            attrs: attributes! { class="bg-card/70 shadow-xs backdrop-blur" },
                            for (value, text, glyph) in tabs {
                                let target = value.to_owned();
                                let href = format!("?tab={value}");
                                tabs_trigger(
                                    active: $(tab.get() == value),
                                    attrs: attributes! {
                                        href=(href)
                                        class="gap-2 aria-[current=page]:bg-primary aria-[current=page]:text-primary-foreground aria-[current=page]:shadow-sm aria-[current=page]:hover:bg-primary"
                                        @click=$(|e: Event| {
                                            e.prevent_default();
                                            tab.set(target.clone());
                                        })
                                    },
                                    icon(data: glyph, attrs: attributes! { class="size-4" })
                                    (text)
                                )
                            }
                        )
                    </div>
                </div>
                tabs_content(
                    attrs: attributes! { :hidden=$(tab.get() != "monthly") },
                    overview_panel(version: version.clone())
                )
                tabs_content(
                    attrs: attributes! { :hidden=$(tab.get() != "records") },
                    records_panel(version: version.clone(), toast: toast.clone())
                )
                tabs_content(
                    attrs: attributes! { :hidden=$(tab.get() != "trends") },
                    <div class="flex flex-col gap-5">
                        summary_tiles(version: version.clone())
                        trends_panel(version: version.clone())
                    </div>
                )
                if is_admin {
                    tabs_content(
                        attrs: attributes! { :hidden=$(tab.get() != "users") },
                        users_panel(toast: toast.clone())
                    )
                }
            )
        </main>
        pwa_install()
    </div>

    toaster(toast: &toast)
})
}

//! The ledger page body (`/`): top bar, three tabs (Monthly, Records, Trends),
//! and above them a row of compact stats with, for admins and adders, the add
//! button. Beside the tabs, links to the plan and the renters on `/rooms`.
//!
//! Data flow: every section that shows records is a **shard** (rendered on the
//! server, re-rendered on its own when the signals it reads change). They all
//! read `version`; after a write succeeds the browser bumps it, so each shard
//! re-renders with fresh data. Tab switching is a browser-only signal, mirrored
//! in the URL (`?tab=`) so a refresh stays on the tab.

use topcoat::{
  Result,
  context::Cx,
  icon::{IconData, icon, iconify::iconify_icon},
  runtime::{Event, signal},
  view::{View, attributes, component, view},
};

use crate::components::app_header::app_header;
use crate::components::button::{ButtonSize, ButtonVariant, button_variants};
use crate::components::pwa_install::pwa_install;
use crate::components::tabs::{tabs, tabs_content, tabs_list, tabs_trigger};
use crate::components::toast::{Toast, toaster};
use crate::features::auth::{Access, Viewer};
use crate::t;
use crate::views::add_record::add_record;
use crate::views::charts::trends_panel;
use crate::views::holds::holds_panel;
use crate::views::overview::{overview_panel, summary_strip, summary_tiles};
use crate::views::records_table::records_panel;

/// The tabs: query value (also the `home_tab` variant), icon.
pub const TABS: [(&str, IconData); 3] = [
  ("monthly", iconify_icon!("lucide:calendar-days")),
  ("records", iconify_icon!("lucide:table-properties")),
  ("trends", iconify_icon!("lucide:chart-column-big")),
];

/// Links beside the tabs: address, `home_link` variant, icon.
const QUICK_LINKS: [(&str, &str, IconData); 2] = [
  ("/rooms?view=plan", "plan", iconify_icon!("lucide:map")),
  (
    "/rooms?view=renters",
    "renters",
    iconify_icon!("lucide:users"),
  ),
];

#[component]
pub async fn home_view(
  cx: &Cx,
  viewer: &Viewer,
  /// One of [`TABS`].
  initial_tab: &str,
) -> Result<impl View> {
  let can_add = viewer.access.can_add();
  let is_admin = viewer.access.is_admin();
  // The panel checks this itself; without it here an empty panel would leave a gap.
  let show_holds = viewer.access != Access::Adder || viewer.can_withhold;
  let tab = signal(cx, || initial_tab.to_owned());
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
                <div class="flex flex-wrap items-center justify-between gap-2">
                    <div class="overflow-x-auto">
                        tabs_list(
                            attrs: attributes! { class="bg-card/70 shadow-xs backdrop-blur" },
                            for (value, glyph) in TABS {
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
                                            let _js = raw!(
                                                "window.history.replaceState(null, '', '/?tab=' + encodeURIComponent(${target}.toString()))",
                                                (),
                                            );
                                        })
                                    },
                                    icon(data: glyph, attrs: attributes! { class="size-4" })
                                    (t!(home_tab, tab: value))
                                )
                            }
                        )
                    </div>
                    <nav
                        class="flex items-center gap-2 max-sm:w-full"
                        aria-label=(t!(home_links))
                    >
                        for (href, link, glyph) in QUICK_LINKS {
                            <a
                                href=(href)
                                class=(topcoat::view::class!(
                                    button_variants(ButtonVariant::Outline, ButtonSize::Sm),
                                    "bg-card/70 shadow-xs max-sm:flex-1",
                                ))
                            >
                                icon(data: glyph, attrs: attributes! { class="size-4" })
                                (t!(home_link, link))
                            </a>
                        }
                    </nav>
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
                        if show_holds {
                            holds_panel(version: version.clone(), toast: toast.clone())
                        }
                        trends_panel(version: version.clone())
                    </div>
                )
            )
        </main>
        pwa_install()
    </div>

    toaster(toast: &toast)
})
}

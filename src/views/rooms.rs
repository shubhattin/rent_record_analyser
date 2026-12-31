//! The rooms page body (`/rooms`): summary tiles, then four modes.
//!
//! - **Plan**: the house drawing ([`plan::rooms_plan`]); click a room to open it
//!   in the side panel ([`room_panel::room_panel`]).
//! - **Rooms**: the same rooms as a filterable table, with the same panel.
//! - **Renters**: everyone who rents or rented ([`renters::renters_list`]) and
//!   the selected renter's profile, documents and stays
//!   ([`renter_panel::renter_panel`]).
//! - **Activity**: who did what ([`activity::activity_panel`]).
//!
//! Everyone with access sees it all; admins and adders manage. Like the
//! ledger, every section is a shard that reads `version`, which the browser
//! bumps after a write (and `assets/cropper.js` after an upload, through the
//! hidden `#rooms-refresh` button).
//!
//! The mode and the selection are mirrored in the URL (`?view=`, `&room=`,
//! `&renter=`), so a refresh stays in place.

pub mod activity;
pub mod plan;
pub mod renter_panel;
pub mod renters;
pub mod room_panel;
pub mod widgets;

use topcoat::asset::asset;
use topcoat::{
  Result,
  context::{Cx, context},
  icon::{IconData, icon, iconify::iconify_icon},
  runtime::{Event, Signal, shard, signal},
  view::{View, attributes, component, view},
};

use crate::components::app_header::app_header;
use crate::components::tabs::{tabs, tabs_content, tabs_list, tabs_trigger};
use crate::components::toast::{Toast, toaster};
use crate::features::auth::{Viewer, require_access};
use crate::features::records::inr;
use crate::features::rooms::{self, RoomState};
use crate::state::AppState;
use crate::{t, tr};
use widgets::cropper_dialog;

/// The modes: `view` query value (also the `rooms_mode` variant), icon.
pub const MODES: [(&str, IconData); 4] = [
  ("plan", iconify_icon!("lucide:map")),
  ("rooms", iconify_icon!("lucide:door-closed")),
  ("renters", iconify_icon!("lucide:users")),
  ("activity", iconify_icon!("lucide:history")),
];

#[component]
pub async fn rooms_view(
  cx: &Cx,
  viewer: &Viewer,
  /// One of [`MODES`].
  initial_mode: &str,
  /// Selected room's code, or empty.
  initial_room: &str,
  /// Selected renter's id, or 0.
  initial_renter: i32,
) -> Result<impl View> {
  let mode = signal(cx, || initial_mode.to_owned());
  let room_sel = signal(cx, || initial_room.to_owned());
  let renter_sel = signal(cx, || initial_renter);
  let version = signal(cx, || 0usize);
  let toast = signal(cx, Toast::default);

  Ok(view! {
    <div class="app-backdrop flex min-h-svh flex-col bg-background text-foreground">
        app_header(viewer: viewer, wide: true)
        <main
            class="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-4 px-4 pt-5 pb-12"
        >
            <div class="fade-in flex flex-col gap-1">
                <a
                    href="/"
                    class="inline-flex w-fit items-center gap-1 text-sm text-muted-foreground transition-colors hover:text-foreground"
                >
                    icon(
                        data: iconify_icon!("lucide:arrow-left"),
                        attrs: attributes! { class="size-4" }
                    )
                    (t!(header_ledger))
                </a>
                <h1 class="text-2xl font-semibold tracking-tight">
                    (t!(header_rooms))
                </h1>
            </div>
            rooms_summary(version: version.clone())
            tabs(
                attrs: attributes! { class="fade-in gap-5" },
                <div class="overflow-x-auto">
                    tabs_list(
                        attrs: attributes! { class="bg-card/70 shadow-xs backdrop-blur" },
                        for (value, glyph) in MODES {
                            let target = value.to_owned();
                            let href = format!("?view={value}");
                            tabs_trigger(
                                active: $(mode.get() == value),
                                attrs: attributes! {
                                    href=(href)
                                    class="gap-2 aria-[current=page]:bg-primary aria-[current=page]:text-primary-foreground aria-[current=page]:shadow-sm aria-[current=page]:hover:bg-primary"
                                    @click=$(|e: Event| {
                                        e.prevent_default();
                                        mode.set(target.clone());
                                        let _js = raw!(
                                            "(() => { const view = ${target}.toString(); const room = ${room_sel}.get().toString(); const renter = ${renter_sel}.get().toString(); const query = new URLSearchParams({ view }); if ((view === 'plan' || view === 'rooms') && room) query.set('room', room); if (view === 'renters' && Number(renter) > 0) query.set('renter', renter); window.history.replaceState(null, '', '/rooms?' + query); })()",
                                            (),
                                        );
                                    })
                                },
                                icon(data: glyph, attrs: attributes! { class="size-4" })
                                (t!(rooms_mode, mode: value))
                            )
                        }
                    )
                </div>
                // Plan and Rooms share the room panel.
                tabs_content(
                    attrs: attributes! {
                        :hidden=$(if mode.get() == "plan" {
                            false
                        } else {
                            mode.get() != "rooms"
                        })
                    },
                    <div
                        class="grid items-start gap-5 lg:grid-cols-[minmax(0,1fr)_24rem]"
                    >
                        <div class="min-w-0">
                            <div :hidden=$(mode.get() != "plan")>
                                plan::rooms_plan(
                                    version: version.clone(),
                                    room_sel: room_sel.clone()
                                )
                            </div>
                            <div :hidden=$(mode.get() != "rooms")>
                                plan::rooms_table(
                                    version: version.clone(),
                                    room_sel: room_sel.clone()
                                )
                            </div>
                        </div>
                        // Not sticky: a sticky ancestor is a stacking context, which
                        // would draw the panel's dialogs under the plan and the header.
                        <aside id="room-panel" class="min-w-0 scroll-mt-20">
                            room_panel::room_panel(
                                version: version.clone(),
                                room_sel: room_sel.clone(),
                                renter_sel: renter_sel.clone(),
                                mode: mode.clone(),
                                toast: toast.clone()
                            )
                        </aside>
                    </div>
                )
                tabs_content(
                    attrs: attributes! { :hidden=$(mode.get() != "renters") },
                    <div
                        class="grid items-start gap-5 lg:grid-cols-[minmax(0,1fr)_26rem]"
                    >
                        <div class="min-w-0">
                            renters::renters_list(
                                version: version.clone(),
                                renter_sel: renter_sel.clone(),
                                toast: toast.clone()
                            )
                        </div>
                        <aside id="renter-panel" class="min-w-0 scroll-mt-20">
                            renter_panel::renter_panel(
                                version: version.clone(),
                                renter_sel: renter_sel.clone(),
                                room_sel: room_sel.clone(),
                                mode: mode.clone(),
                                toast: toast.clone()
                            )
                        </aside>
                    </div>
                )
                tabs_content(
                    attrs: attributes! { :hidden=$(mode.get() != "activity") },
                    activity::activity_panel(version: version.clone())
                )
            )
        </main>
    </div>

    cropper_dialog(version: &version, toast: &toast)
    toaster(toast: &toast)
    <script src=(asset!("../../assets/cropper.js"))></script>
})
}

/// One stat tile.
#[component]
async fn tile(
  cx: &Cx,
  glyph: IconData,
  title: &str,
  value: &str,
  detail: &str,
  tone: &str,
) -> Result<impl View> {
  Ok(view! {
    <div
        class="flex min-w-0 items-center gap-3 rounded-xl border bg-card/80 p-3 shadow-xs"
    >
        <span
            class=(format!(
                "inline-flex size-9 shrink-0 items-center justify-center rounded-lg {tone}",
            ))
        >
            icon(data: glyph, attrs: attributes! { class="size-4" })
        </span>
        <div class="flex min-w-0 flex-col">
            <span class="text-xs text-muted-foreground">(title)</span>
            <span class="text-lg leading-tight font-semibold tabular-nums">
                (value)
            </span>
            <span class="truncate text-xs text-muted-foreground">(detail)</span>
        </div>
    </div>
})
}

/// Occupied / vacant / not for rent counts, current renters and rent.
#[shard]
pub async fn rooms_summary(cx: &Cx, version: Signal<usize>) -> Result<impl View> {
  require_access(cx).await?;
  let _ = version.get();
  let db = &context::<AppState>(cx).db;
  let rooms = rooms::rooms_overview(db).await.unwrap_or_default();
  let count = |state: RoomState| rooms.iter().filter(|r| r.state() == state).count();
  let codes = |state: RoomState| {
    let list: Vec<&str> = rooms
      .iter()
      .filter(|r| r.state() == state)
      .map(|r| r.room.code.as_str())
      .collect();
    if list.is_empty() {
      tr!(cx, rooms_none)
    } else {
      list.join(", ")
    }
  };
  let occupied = count(RoomState::Occupied);
  let rentable = rooms.iter().filter(|r| r.room.rentable).count();
  let mut renters: Vec<i32> = rooms
    .iter()
    .flat_map(|r| r.current.iter().map(|s| s.stay.renter_id))
    .collect();
  renters.sort_unstable();
  renters.dedup();
  let rent: i64 = rooms.iter().filter_map(|r| r.rent()).sum();
  let occupied_value = format!("{occupied} / {rentable}");
  let vacant_value = count(RoomState::Vacant).to_string();
  let off_value = count(RoomState::NotRentable).to_string();
  let renters_value = renters.len().to_string();
  let rent_value = inr(rent);
  let rent_detail = tr!(cx, rooms_rent_agreed, amount: rent_value);
  let occupied_title = tr!(cx, room_state, state: "occupied");
  let occupied_detail = tr!(cx, rooms_of_rentable);
  let vacant_title = tr!(cx, room_state, state: "vacant");
  let renters_title = tr!(cx, rooms_renters_now);
  let off_title = tr!(cx, room_state, state: "not_rentable");
  let vacant_codes = codes(RoomState::Vacant);
  let off_codes = codes(RoomState::NotRentable);
  Ok(view! {
    <div class="fade-in grid grid-cols-2 gap-2 sm:grid-cols-4">
        tile(
            glyph: iconify_icon!("lucide:user-round-check"),
            title: &occupied_title,
            value: &occupied_value,
            detail: &occupied_detail,
            tone: "bg-primary/10 text-primary"
        )
        tile(
            glyph: iconify_icon!("lucide:door-open"),
            title: &vacant_title,
            value: &vacant_value,
            detail: &vacant_codes,
            tone: "bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
        )
        tile(
            glyph: iconify_icon!("lucide:users"),
            title: &renters_title,
            value: &renters_value,
            detail: &rent_detail,
            tone: "bg-sky-500/10 text-sky-700 dark:text-sky-300"
        )
        tile(
            glyph: iconify_icon!("lucide:ban"),
            title: &off_title,
            value: &off_value,
            detail: &off_codes,
            tone: "bg-muted text-muted-foreground"
        )
    </div>
})
}

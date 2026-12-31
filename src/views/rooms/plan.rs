//! The Plan view (the house drawing from [`crate::features::floor_plan`],
//! rooms coloured by state) and the Rooms table. Both set `room_sel`; the room
//! panel beside them shows that room.

use std::collections::HashMap;

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, shard, signal},
  view::{View, attributes, view},
};

use crate::components::empty::empty;
use crate::components::segments::segments;
use crate::components::table::{
  table, table_body, table_cell, table_head, table_header, table_row,
};
use crate::features::auth::require_access;
use crate::features::floor_plan::{FLOORS, SpaceKind, floor_name};
use crate::features::lang::date_label;
use crate::features::rooms::{self, RoomInfo, RoomState};
use crate::state::AppState;
use crate::views::rooms::widgets::{rent_text, state_badge, state_icon};
use crate::{t, tr};

/// Room box colours per state (selected rooms get a ring).
fn room_classes(state: RoomState) -> &'static str {
  match state {
    RoomState::Occupied => "border-primary/50 bg-primary/15 text-foreground hover:bg-primary/25",
    RoomState::Vacant => {
      "border-dashed border-emerald-600/60 bg-emerald-500/10 text-emerald-900 hover:bg-emerald-500/20 dark:border-emerald-400/50 dark:text-emerald-100"
    }
    RoomState::NotRentable => {
      "border-border bg-muted text-muted-foreground hover:bg-muted/70 bg-[repeating-linear-gradient(135deg,transparent_0_7px,color-mix(in_oklch,var(--foreground)_7%,transparent)_7px_9px)]"
    }
  }
}

fn fixture_classes(kind: SpaceKind) -> &'static str {
  match kind {
    SpaceKind::Bath | SpaceKind::Wc => {
      "border-sky-500/30 bg-sky-500/10 text-sky-800 dark:text-sky-200"
    }
    SpaceKind::Kitchen => "border-amber-500/30 bg-amber-500/10 text-amber-800 dark:text-amber-200",
    SpaceKind::Puja => "border-orange-500/40 bg-orange-500/15 text-orange-800 dark:text-orange-200",
    SpaceKind::Stairs => {
      "border-border bg-[repeating-linear-gradient(0deg,transparent_0_9px,color-mix(in_oklch,var(--foreground)_14%,transparent)_9px_10px)] text-muted-foreground"
    }
    SpaceKind::Entrance | SpaceKind::Open => {
      "border-dashed border-border bg-transparent text-muted-foreground"
    }
    SpaceKind::Room => "",
  }
}

fn fixture_icon(kind: SpaceKind) -> topcoat::icon::IconData {
  match kind {
    SpaceKind::Bath => iconify_icon!("lucide:bath"),
    SpaceKind::Wc => iconify_icon!("lucide:toilet"),
    SpaceKind::Kitchen => iconify_icon!("lucide:cooking-pot"),
    SpaceKind::Puja => iconify_icon!("lucide:flame"),
    SpaceKind::Stairs => iconify_icon!("lucide:footprints"),
    SpaceKind::Entrance => iconify_icon!("lucide:door-open"),
    SpaceKind::Open | SpaceKind::Room => iconify_icon!("lucide:square-dashed"),
  }
}

/// `left/top/width/height` in % of the floor, with a hairline gap.
fn place(x: f32, y: f32, w: f32, h: f32, fw: f32, fh: f32) -> String {
  format!(
    "left:calc({:.3}% + 1.5px);top:calc({:.3}% + 1.5px);width:calc({:.3}% - 3px);height:calc({:.3}% - 3px)",
    x / fw * 100.0,
    y / fh * 100.0,
    w / fw * 100.0,
    h / fh * 100.0,
  )
}

/// First names of the current renters, or what the room is.
fn room_caption(cx: &Cx, info: &RoomInfo) -> String {
  match info.state() {
    RoomState::Occupied => info
      .current
      .iter()
      .map(|s| {
        s.renter_name
          .split_whitespace()
          .next()
          .unwrap_or("")
          .to_owned()
      })
      .collect::<Vec<_>>()
      .join(", "),
    RoomState::Vacant => tr!(cx, room_state, state: "vacant"),
    RoomState::NotRentable => info
      .room
      .usage
      .clone()
      .unwrap_or_else(|| tr!(cx, room_state, state: "not_rentable")),
  }
}

// Clicking a room also puts it in the URL and scrolls the panel into view on
// narrow screens (it sits below the plan there).

#[shard]
pub async fn rooms_plan(
  cx: &Cx,
  version: Signal<usize>,
  room_sel: Signal<String>,
) -> Result<impl View> {
  require_access(cx).await?;
  let _ = version.get();
  let db = &context::<AppState>(cx).db;
  let loaded = rooms::rooms_overview(db).await;
  let error = loaded.as_ref().err().map(|e| e.text(cx));
  let load_failed = tr!(cx, plan_load_failed);
  let infos = loaded.unwrap_or_default();
  let by_code: HashMap<String, RoomInfo> = infos
    .iter()
    .map(|i| (i.room.code.clone(), i.clone()))
    .collect();
  let drawn: Vec<&str> = FLOORS
    .iter()
    .flat_map(|f| f.spaces.iter().filter(|s| s.kind.is_room()).map(|s| s.code))
    .collect();
  let undrawn: Vec<RoomInfo> = infos
    .iter()
    .filter(|i| !drawn.contains(&i.room.code.as_str()))
    .cloned()
    .collect();

  Ok(view! {
    <div class="flex flex-col gap-4">
        if let Some(error) = &error {
            <div class="rounded-xl border bg-card">
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: &load_failed,
                    description: Some(error.as_str())
                )
            </div>
        }
        <div
            class="flex flex-wrap items-center gap-x-4 gap-y-1.5 text-xs text-muted-foreground"
        >
            <span class="inline-flex items-center gap-1.5">
                <span class="size-3 rounded-sm border border-primary/50 bg-primary/20"></span>
                (t!(room_state, state: "occupied"))
            </span>
            <span class="inline-flex items-center gap-1.5">
                <span
                    class="size-3 rounded-sm border border-dashed border-emerald-600/60 bg-emerald-500/15"
                ></span>
                (t!(room_state, state: "vacant"))
            </span>
            <span class="inline-flex items-center gap-1.5">
                <span class="size-3 rounded-sm border bg-muted"></span>
                (t!(room_state, state: "not_rentable"))
            </span>
            <span class="ml-auto">(t!(plan_hint))</span>
        </div>
        <div class="grid gap-4 sm:grid-cols-2">
            for floor in FLOORS {
                let ratio = format!(
                    "aspect-ratio:{} / {};background-image:linear-gradient(to right,color-mix(in oklch,var(--border) 55%,transparent) 1px,transparent 1px),linear-gradient(to bottom,color-mix(in oklch,var(--border) 55%,transparent) 1px,transparent 1px);background-size:calc(100% / {}) calc(100% / {})",
                    floor.width,
                    floor.depth,
                    floor.width / 5.0,
                    floor.depth / 5.0,
                );
                let on_floor: Vec<&RoomInfo> = infos
                    .iter()
                    .filter(|i| i.room.code.starts_with(floor.digit))
                    .collect();
                let vacant = on_floor
                    .iter()
                    .filter(|i| i.state() == RoomState::Vacant)
                    .count();
                <section
                    class="flex min-w-0 flex-col gap-2 rounded-xl border bg-card/80 p-3 shadow-xs"
                >
                    <div class="flex items-baseline justify-between gap-2">
                        <h2 class="text-sm font-semibold">
                            (floor_name(cx, &floor.digit.to_string()))
                        </h2>
                        <span class="text-xs text-muted-foreground tabular-nums">
                            (t!(plan_floor_count, rooms: on_floor.len(), vacant))
                        </span>
                    </div>
                    <div
                        class="@container relative w-full rounded-lg border-2 border-foreground/15 bg-background"
                        style=(ratio)
                    >
                        for space in floor.spaces {
                            let style = place(
                                space.x,
                                space.y,
                                space.w,
                                space.h,
                                floor.width,
                                floor.depth,
                            );
                            if space.kind.is_room() {
                                if let Some(info) = by_code.get(space.code) {
                                    let state = info.state();
                                    let code = space.code.to_owned();
                                    let space_code = space.code;
                                    let caption = room_caption(cx, info);
                                    let label = format!(
                                        "{} · {caption}",
                                        tr!(cx, room_name, code: space.code),
                                    );
                                    <button
                                        type="button"
                                        title=(&label)
                                        aria-label=(&label)
                                        style=(style)
                                        class=(format!(
                                            "absolute flex cursor-pointer flex-col items-center justify-center gap-0.5 overflow-hidden rounded-md border px-0.5 text-center transition-[background-color,box-shadow] outline-none focus-visible:ring-[3px] focus-visible:ring-ring/60 aria-pressed:z-10 aria-pressed:ring-[3px] aria-pressed:ring-ring {}",
                                            room_classes(state),
                                        ))
                                        :aria-pressed=$(if room_sel.get() == space_code {
                                            "true"
                                        } else {
                                            "false"
                                        })
                                        @click=$(|_e: Event| {
                                            room_sel.set(code.clone());
                                            let _js = raw!(
                                                "(() => { window.history.replaceState(null, '', '/rooms?view=plan&room=' + encodeURIComponent(${code}.toString())); if (window.innerWidth < 1024) document.getElementById('room-panel')?.scrollIntoView({ behavior: 'smooth', block: 'start' }); })()",
                                                (),
                                            );
                                        })
                                    >
                                        <span
                                            class="text-[clamp(11px,6cqw,19px)] leading-none font-semibold tabular-nums"
                                        >
                                            (space.code)
                                        </span>
                                        <span
                                            class="line-clamp-2 max-w-full text-[clamp(8px,3.4cqw,12px)] leading-tight break-words"
                                        >
                                            (&caption)
                                        </span>
                                    </button>
                                } else {
                                    <div
                                        style=(style)
                                        class="absolute flex items-center justify-center rounded-md border border-dashed text-[clamp(9px,4cqw,13px)] text-muted-foreground"
                                    >
                                        (space.code)
                                    </div>
                                }
                            } else {
                                <div
                                    style=(style)
                                    aria-hidden="true"
                                    class=(format!(
                                        "pointer-events-none absolute flex flex-col items-center justify-center gap-0.5 overflow-hidden rounded-md border text-center {}",
                                        fixture_classes(space.kind),
                                    ))
                                >
                                    icon(
                                        data: fixture_icon(space.kind),
                                        attrs: attributes! { class="size-[clamp(10px,4cqw,16px)] opacity-70" }
                                    )
                                    <span class="text-[clamp(8px,3.2cqw,12px)] leading-tight">
                                        (t!(plan_fixture, kind: space.kind.slug(), label: space.label))
                                    </span>
                                </div>
                            }
                        }
                    </div>
                </section>
            }
        </div>
        if !undrawn.is_empty() {
            <div
                class="flex flex-wrap items-center gap-2 rounded-xl border bg-card/80 p-3 text-sm shadow-xs"
            >
                <span class="text-muted-foreground">(t!(plan_undrawn))</span>
                for info in &undrawn {
                    let code = info.room.code.clone();
                    <button
                        type="button"
                        class="cursor-pointer rounded-md border px-2 py-0.5 tabular-nums hover:bg-muted"
                        @click=$(|_e: Event| {
                            room_sel.set(code.clone());
                            let _js = raw!(
                                "window.history.replaceState(null, '', '/rooms?view=plan&room=' + encodeURIComponent(${code}.toString()))",
                                (),
                            );
                        })
                    >
                        (&info.room.code)
                    </button>
                }
            </div>
        }
    </div>
})
}

/// `all`, or a [`RoomState`] slug (`rooms_filter` variants).
const FILTERS: [&str; 4] = ["all", "vacant", "occupied", "not_rentable"];

#[shard]
pub async fn rooms_table(
  cx: &Cx,
  version: Signal<usize>,
  room_sel: Signal<String>,
) -> Result<impl View> {
  require_access(cx).await?;
  let _ = version.get();
  let filter = signal(cx, || "all".to_owned());
  let wanted = filter.get();
  let db = &context::<AppState>(cx).db;
  let loaded = rooms::rooms_overview(db).await;
  let error = loaded.as_ref().err().map(|e| e.text(cx));
  let load_failed = tr!(cx, plan_load_failed);
  let infos: Vec<RoomInfo> = loaded
    .unwrap_or_default()
    .into_iter()
    .filter(|i| wanted == "all" || i.state().slug() == wanted)
    .collect();
  let filters = FILTERS.map(|filter| (filter, tr!(cx, rooms_filter, filter)));
  let filter_label = tr!(cx, rooms_filter_label);
  let none_title = tr!(cx, rooms_table_empty);
  let none_hint = tr!(cx, rooms_table_empty_hint);

  Ok(view! {
    <div class="flex flex-col gap-3">
        segments(label: &filter_label, options: &filters, value: &filter)
        <div class="overflow-hidden rounded-xl border bg-card shadow-xs">
            if let Some(error) = &error {
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: &load_failed,
                    description: Some(error.as_str())
                )
            } else if infos.is_empty() {
                empty(
                    icon_data: iconify_icon!("lucide:door-closed"),
                    title: &none_title,
                    description: Some(none_hint.as_str())
                )
            } else {
                <div class="overflow-x-auto">
                    table(
                        table_header(
                            attrs: attributes! { class="bg-muted/40" },
                            table_row(
                                table_head((t!(rooms_col_room)))
                                table_head((t!(rooms_col_status)))
                                table_head((t!(home_link, link: "renters")))
                                table_head(
                                    attrs: attributes! { class="max-sm:hidden" },
                                    (t!(users_since))
                                )
                                table_head(
                                    attrs: attributes! { class="text-right" },
                                    (t!(common_rent))
                                )
                            )
                        )
                        table_body(
                            #[key(info.room.code.clone())]
                            for info in &infos {
                                let state = info.state();
                                let code = info.room.code.clone();
                                let row_code = info.room.code.clone();
                                let names = info
                                    .current
                                    .iter()
                                    .map(|s| s.renter_name.clone())
                                    .collect::<Vec<_>>()
                                    .join(", ");
                                let since = info
                                    .current
                                    .iter()
                                    .map(|s| s.stay.start_date)
                                    .min()
                                    .map(
                                        |d| d.map_or_else(
                                                || tr!(cx, rooms_before_records),
                                                |d| date_label(cx, d),
                                            ),
                                    );
                                let rent = rent_text(cx, info.rent());
                                let default_rent = rent_text(
                                    cx,
                                    info.room.default_rent.map(i64::from),
                                );
                                table_row(
                                    attrs: attributes! {
                                        class="cursor-pointer aria-selected:bg-primary/5"
                                        :aria-selected=$(if room_sel.get() == row_code {
                                            "true"
                                        } else {
                                            "false"
                                        })
                                        @click=$(|_e: Event| {
                                            room_sel.set(code.clone());
                                            let _js = raw!(
                                                "(() => { window.history.replaceState(null, '', '/rooms?view=rooms&room=' + encodeURIComponent(${code}.toString())); if (window.innerWidth < 1024) document.getElementById('room-panel')?.scrollIntoView({ behavior: 'smooth', block: 'start' }); })()",
                                                (),
                                            );
                                        })
                                    },
                                    table_cell(
                                        <div class="flex flex-col">
                                            <span class="font-semibold tabular-nums">
                                                (&info.room.code)
                                            </span>
                                            <span class="text-xs text-muted-foreground">
                                                (floor_name(cx, &info.room.code))
                                            </span>
                                        </div>
                                    )
                                    table_cell(
                                        <span
                                            class=(format!(
                                                "inline-flex items-center gap-1 rounded-md border px-2 py-0.5 text-xs font-medium {}",
                                                state_badge(state),
                                            ))
                                        >
                                            icon(
                                                data: state_icon(state),
                                                attrs: attributes! { class="size-3" }
                                            )
                                            (state.label())
                                        </span>
                                        if let Some(usage) = &info.room.usage {
                                            <span class="ml-1.5 text-xs text-muted-foreground">
                                                (usage)
                                            </span>
                                        }
                                    )
                                    table_cell(
                                        attrs: attributes! { class="max-w-48 truncate" },
                                        if names.is_empty() {
                                            <span class="text-muted-foreground">"—"</span>
                                        } else {
                                            (&names)
                                        }
                                    )
                                    table_cell(
                                        attrs: attributes! {
                                            class="whitespace-nowrap text-muted-foreground max-sm:hidden"
                                        },
                                        (since.as_deref().unwrap_or("—"))
                                    )
                                    table_cell(
                                        attrs: attributes! { class="text-right whitespace-nowrap tabular-nums" },
                                        if let Some(rent) = &rent {
                                            (rent)
                                        } else if let Some(rent) = &default_rent {
                                            <span
                                                class="text-muted-foreground"
                                                title=(t!(rooms_field, what: "default_rent"))
                                            >
                                                (rent)
                                            </span>
                                        } else {
                                            "—"
                                        }
                                    )
                                )
                            }
                        )
                    )
                </div>
            }
        </div>
    </div>
})
}

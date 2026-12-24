//! The side panel for the selected room (`room_sel`): its state, who lives
//! there now, past stays and recent activity. Admins and adders also get:
//!
//! - **Add renter**: an existing renter or a new one (created on the spot),
//!   with an optional start date (empty = since before records) and terms.
//! - Per current stay: edit, move to another room (ends this stay and starts
//!   one there on the same day), move out, delete (for mistakes).
//! - **Room settings**: for rent or not, what the room is used for, notes.

use std::collections::HashMap;

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, procedure, shard, signal},
  view::{View, ViewExt, attributes, component, element_id, view},
};

use crate::components::alert_dialog::alert_dialog;
use crate::components::button::{ButtonSize, ButtonVariant, button, button_variants};
use crate::components::dialog::{
  dialog, dialog_content, dialog_description, dialog_footer, dialog_header, dialog_title,
};
use crate::components::dropdown_menu::{
  dropdown_menu, dropdown_menu_content, dropdown_menu_item, dropdown_menu_separator,
  dropdown_menu_trigger,
};
use crate::components::empty::empty;
use crate::components::floating::FloatingAlign;
use crate::components::label::label;
use crate::components::toast::Toast;
use crate::entities::tenancies;
use crate::features::auth::{require_access, require_adder, user_names};
use crate::features::floor_plan::floor_name;
use crate::features::records::{inr, today};
use crate::features::rooms::{
  self, ActivityScope, AssignInput, RoomInput, RoomState, StayInput, TermsInput, date_label,
  period_label,
};
use crate::state::AppState;
use crate::views::rooms::activity::activity_list;
use crate::views::rooms::widgets::{
  SEGMENT, SELECT, TEXTAREA, busy_icon, date_value, form_error, num_value, state_badge, state_icon,
  terms_fields, text_field,
};

type Answer = std::result::Result<String, String>;

// ---------------------------------------------------------------------------
// Procedures (own endpoints: always re-check access)
// ---------------------------------------------------------------------------

#[procedure]
async fn update_room_proc(
  cx: &Cx,
  code: String,
  rentable: bool,
  usage: String,
  notes: String,
) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let input = RoomInput {
    rentable,
    usage,
    notes,
  };
  Ok(rooms::update_room(db, &viewer.user.id, &code, &input).await)
}

#[procedure]
#[allow(clippy::too_many_arguments)]
async fn assign_proc(
  cx: &Cx,
  code: String,
  renter_id: String,
  new_name: String,
  new_phone: String,
  start: String,
  rent: String,
  deposit: String,
  occupants: String,
  notes: String,
) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let input = AssignInput {
    room_code: code,
    renter_id: renter_id.trim().parse().unwrap_or(0).max(0),
    new_name,
    new_phone,
    start,
    terms: TermsInput {
      monthly_rent: rent,
      deposit,
      occupants,
      notes,
    },
  };
  Ok(rooms::assign(db, &viewer.user.id, &input).await)
}

#[procedure]
#[allow(clippy::too_many_arguments)]
async fn update_stay_proc(
  cx: &Cx,
  id: i32,
  start: String,
  end: String,
  rent: String,
  deposit: String,
  occupants: String,
  notes: String,
) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let input = StayInput {
    start,
    end,
    terms: TermsInput {
      monthly_rent: rent,
      deposit,
      occupants,
      notes,
    },
  };
  Ok(rooms::update_stay(db, &viewer.user.id, id, &input).await)
}

#[procedure]
async fn end_stay_proc(cx: &Cx, id: i32, date: String) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  Ok(rooms::end_stay(db, &viewer.user.id, id, &date).await)
}

#[procedure]
async fn transfer_proc(cx: &Cx, id: i32, to: String, date: String) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  Ok(rooms::transfer(db, &viewer.user.id, id, &to, &date).await)
}

#[procedure]
async fn delete_stay_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  Ok(rooms::delete_stay(db, &viewer.user.id, id).await)
}

// ---------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------

/// Rent · deposit · people, for a stay.
fn terms_line(stay: &tenancies::Model) -> String {
  let mut parts = Vec::new();
  if let Some(rent) = stay.monthly_rent {
    parts.push(format!("{}/mo", inr(rent.into())));
  }
  if let Some(deposit) = stay.deposit {
    parts.push(format!("{} deposit", inr(deposit.into())));
  }
  if let Some(n) = stay.occupants {
    parts.push(if n == 1 {
      "1 person".to_owned()
    } else {
      format!("{n} people")
    });
  }
  parts.join(" · ")
}

/// Small key/value line.
#[component]
async fn fact(cx: &Cx, title: &str, value: &str) -> Result<impl View> {
  Ok(view! {
    <div class="flex min-w-0 flex-col">
        <span class="text-xs text-muted-foreground">(title)</span>
        <span class="truncate text-sm font-medium">(value)</span>
    </div>
})
}

#[shard]
pub async fn room_panel(
  cx: &Cx,
  version: Signal<usize>,
  room_sel: Signal<String>,
  renter_sel: Signal<i32>,
  mode: Signal<String>,
  toast: Signal<Toast>,
) -> Result<impl View> {
  let viewer = require_access(cx).await?;
  let can_manage = viewer.access.can_add();
  let _ = version.get();
  let code = rooms::valid_code(&room_sel.get()).unwrap_or_default();
  let state = context::<AppState>(cx);
  let db = &state.db;
  let today_s = date_value(Some(today()));

  let loaded = if code.is_empty() {
    Ok(None)
  } else {
    rooms::room_detail(db, &code).await
  };
  let (error, detail) = match loaded {
    Ok(d) => (None, d),
    Err(e) => (Some(e), None),
  };
  let all_renters = if can_manage && detail.is_some() {
    rooms::renters_list(db).await.unwrap_or_default()
  } else {
    Vec::new()
  };
  let other_rooms = if can_manage && detail.is_some() {
    rooms::rooms_overview(db).await.unwrap_or_default()
  } else {
    Vec::new()
  };
  let log = if detail.is_some() {
    rooms::activity(db, ActivityScope::Room(&code), 8)
      .await
      .unwrap_or_default()
  } else {
    Vec::new()
  };
  let mut user_ids: Vec<&str> = log.iter().map(|a| a.user_id.as_str()).collect();
  if let Some((_, stays)) = &detail {
    user_ids.extend(stays.iter().map(|s| s.stay.created_by.as_str()));
  }
  user_ids.sort_unstable();
  user_ids.dedup();
  let names: HashMap<String, String> = user_names(cx, &user_ids).await;

  // Room settings.
  let r_open = signal(cx, || false);
  let r_saving = signal(cx, || false);
  let r_error = signal(cx, String::new);
  let r_rentable = signal(cx, || true);
  let r_usage = signal(cx, String::new);
  let r_notes = signal(cx, String::new);
  // Add renter.
  let a_open = signal(cx, || false);
  let a_saving = signal(cx, || false);
  let a_error = signal(cx, String::new);
  let a_new = signal(cx, || false);
  let a_renter = signal(cx, String::new);
  let a_name = signal(cx, String::new);
  let a_phone = signal(cx, String::new);
  let a_start = signal(cx, String::new);
  let a_rent = signal(cx, String::new);
  let a_deposit = signal(cx, String::new);
  let a_occupants = signal(cx, String::new);
  let a_notes = signal(cx, String::new);
  // Edit stay.
  let s_open = signal(cx, || false);
  let s_saving = signal(cx, || false);
  let s_error = signal(cx, String::new);
  let s_id = signal(cx, || 0i32);
  let s_name = signal(cx, String::new);
  let s_start = signal(cx, String::new);
  let s_end = signal(cx, String::new);
  let s_rent = signal(cx, String::new);
  let s_deposit = signal(cx, String::new);
  let s_occupants = signal(cx, String::new);
  let s_notes = signal(cx, String::new);
  // Move out.
  let m_open = signal(cx, || false);
  let m_saving = signal(cx, || false);
  let m_error = signal(cx, String::new);
  let m_id = signal(cx, || 0i32);
  let m_name = signal(cx, String::new);
  let m_date = signal(cx, String::new);
  // Move to another room.
  let t_open = signal(cx, || false);
  let t_saving = signal(cx, || false);
  let t_error = signal(cx, String::new);
  let t_id = signal(cx, || 0i32);
  let t_name = signal(cx, String::new);
  let t_to = signal(cx, String::new);
  let t_date = signal(cx, String::new);
  // Delete stay.
  let d_open = signal(cx, || false);
  let d_saving = signal(cx, || false);
  let d_id = signal(cx, || 0i32);
  let d_summary = signal(cx, String::new);

  let Some((info, stays)) = detail else {
    return Ok(view! {
        <div class="rounded-xl border bg-card shadow-xs">
            if let Some(error) = &error {
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: "Couldn't load the room",
                    description: Some(error.as_str())
                )
            } else if code.is_empty() {
                empty(
                    icon_data: iconify_icon!("lucide:mouse-pointer-click"),
                    title: "Pick a room",
                    description: Some(
                        "Tap a room on the plan or in the list to see who lives there, its history and what you can change.",
                    )
                )
            } else {
                empty(
                    icon_data: iconify_icon!("lucide:search-x"),
                    title: "No such room",
                    description: Some("This room doesn't exist (any more).")
                )
            }
        </div>
    }
    .boxed());
  };

  let room_state = info.state();
  let rentable = info.room.rentable;
  let usage_s = info.room.usage.clone().unwrap_or_default();
  let notes_s = info.room.notes.clone().unwrap_or_default();
  let in_room: Vec<i32> = info.current.iter().map(|s| s.stay.renter_id).collect();
  let choices: Vec<(String, String)> = all_renters
    .iter()
    .filter(|r| !in_room.contains(&r.renter.id))
    .map(|r| {
      let mut text = r.renter.name.clone();
      if let Some(phone) = &r.renter.phone {
        text.push_str(&format!(" · {phone}"));
      }
      if !r.rooms.is_empty() {
        text.push_str(&format!(" · in {}", r.rooms.join(", ")));
      }
      (r.renter.id.to_string(), text)
    })
    .collect();
  let first_choice = choices.first().map(|c| c.0.clone()).unwrap_or_default();
  let has_choices = !choices.is_empty();
  let targets: Vec<(String, String)> = other_rooms
    .iter()
    .filter(|r| r.room.rentable && r.room.code != code)
    .map(|r| {
      let what = match r.state() {
        RoomState::Vacant => "vacant".to_owned(),
        _ => format!("occupied ({})", r.current.len()),
      };
      (
        r.room.code.clone(),
        format!("Room {} · {what}", r.room.code),
      )
    })
    .collect();
  let first_target = targets
    .iter()
    .find(|t| t.1.ends_with("vacant"))
    .or(targets.first())
    .map(|t| t.0.clone())
    .unwrap_or_default();
  let past: Vec<rooms::Stay> = stays
    .into_iter()
    .filter(|s| s.stay.end_date.is_some())
    .collect();
  let title = format!("Room {code}");
  let floor = floor_name(&code);
  let code_a = code.clone();
  let code_r = code.clone();
  let first_choice_a = first_choice.clone();

  Ok(view! {
    <div class="flex flex-col gap-4 rounded-xl border bg-card p-4 shadow-xs">
        <div class="flex items-start justify-between gap-3">
            <div class="flex min-w-0 flex-col gap-1">
                <h2 class="text-xl font-semibold tracking-tight tabular-nums">
                    (&title)
                </h2>
                <div
                    class="flex flex-wrap items-center gap-2 text-xs text-muted-foreground"
                >
                    <span
                        class=(format!(
                            "inline-flex items-center gap-1 rounded-md border px-2 py-0.5 font-medium {}",
                            state_badge(room_state),
                        ))
                    >
                        icon(
                            data: state_icon(room_state),
                            attrs: attributes! { class="size-3" }
                        )
                        (room_state.label())
                    </span>
                    (&floor)
                    if let Some(usage) = &info.room.usage {
                        " · "
                        (usage)
                    }
                </div>
            </div>
            if can_manage {
                button(
                    variant: ButtonVariant::Outline,
                    size: ButtonSize::Sm,
                    attrs: attributes! {
                        type="button"
                        class="shrink-0 gap-1.5"
                        @click=$(|_e: Event| {
                            r_rentable.set(rentable);
                            r_usage.set(usage_s.clone());
                            r_notes.set(notes_s.clone());
                            r_error.set("".to_owned());
                            r_open.set(true);
                        })
                    },
                    icon(
                        data: iconify_icon!("lucide:settings-2"),
                        attrs: attributes! { class="size-3.5" }
                    )
                    "Settings"
                )
            }
        </div>
        if let Some(notes) = &info.room.notes {
            <p
                class="rounded-lg bg-muted/50 px-3 py-2 text-sm whitespace-pre-line text-muted-foreground"
            >
                (notes)
            </p>
        }

        // ---- Living here now ----
        <section class="flex flex-col gap-2">
            <div class="flex items-center justify-between gap-2">
                <h3 class="text-sm font-semibold">"Living here"</h3>
                if can_manage {
                    if rentable {
                        button(
                            size: ButtonSize::Sm,
                            attrs: attributes! {
                                type="button"
                                class="gap-1.5"
                                @click=$(|_e: Event| {
                                    a_new.set(!has_choices);
                                    a_renter.set(first_choice_a.clone());
                                    a_name.set("".to_owned());
                                    a_phone.set("".to_owned());
                                    a_start.set("".to_owned());
                                    a_rent.set("".to_owned());
                                    a_deposit.set("".to_owned());
                                    a_occupants.set("".to_owned());
                                    a_notes.set("".to_owned());
                                    a_error.set("".to_owned());
                                    a_open.set(true);
                                })
                            },
                            icon(
                                data: iconify_icon!("lucide:user-plus"),
                                attrs: attributes! { class="size-3.5" }
                            )
                            "Add renter"
                        )
                    }
                }
            </div>
            if info.current.is_empty() {
                <p
                    class="rounded-lg border border-dashed px-3 py-4 text-center text-sm text-muted-foreground"
                >
                    if rentable {
                        "Nobody lives here now."
                    } else {
                        "Not for rent. Change that in Settings to add a renter."
                    }
                </p>
            } else {
                <ul class="flex flex-col gap-2">
                    #[key(stay.stay.id)]
                    for stay in &info.current {
                        let renter_id = stay.stay.renter_id;
                        let id = stay.stay.id;
                        let name = stay.renter_name.clone();
                        let since = stay.stay.start_date.map_or_else(
                            || "Before records".to_owned(),
                            date_label,
                        );
                        let terms = terms_line(&stay.stay);
                        let start_v = date_value(stay.stay.start_date);
                        let rent_v = num_value(stay.stay.monthly_rent);
                        let deposit_v = num_value(stay.stay.deposit);
                        let occupants_v = num_value(stay.stay.occupants);
                        let notes_v = stay.stay.notes.clone().unwrap_or_default();
                        let summary = format!(
                            "{} in room {} ({})",
                            name,
                            code,
                            period_label(stay.stay.start_date, None),
                        );
                        let today_m = today_s.clone();
                        let today_t = today_s.clone();
                        let target_t = first_target.clone();
                        let menu = element_id(cx);
                        <li
                            class="flex items-start gap-3 rounded-lg border bg-background/60 p-3"
                        >
                            <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                                <button
                                    type="button"
                                    class="w-fit cursor-pointer truncate text-left font-medium underline-offset-4 hover:underline"
                                    @click=$(|_e: Event| {
                                        renter_sel.set(renter_id);
                                        mode.set("renters".to_owned());
                                    })
                                >
                                    (&stay.renter_name)
                                </button>
                                <span class="text-xs text-muted-foreground">
                                    "Since "
                                    (&since)
                                </span>
                                if !terms.is_empty() {
                                    <span class="text-xs text-muted-foreground tabular-nums">
                                        (&terms)
                                    </span>
                                }
                                if let Some(notes) = &stay.stay.notes {
                                    <span
                                        class="text-xs whitespace-pre-line text-muted-foreground"
                                    >
                                        (notes)
                                    </span>
                                }
                            </div>
                            if can_manage {
                                dropdown_menu(
                                    dropdown_menu_trigger(
                                        target: &menu,
                                        attrs: attributes! {
                                            aria-label="Stay actions"
                                            class=(topcoat::view::class!(
                                                button_variants(ButtonVariant::Ghost, ButtonSize::Icon),
                                                "[&]:size-8",
                                            ))
                                        },
                                        icon(
                                            data: iconify_icon!("lucide:ellipsis-vertical"),
                                            attrs: attributes! { class="size-4" }
                                        )
                                    )
                                    dropdown_menu_content(
                                        id: &menu,
                                        align: FloatingAlign::End,
                                        attrs: attributes! { class="w-48" },
                                        dropdown_menu_item(
                                            close: Some(&menu),
                                            attrs: attributes! {
                                                @click=$(|_e: Event| {
                                                    s_id.set(id);
                                                    s_name.set(name.clone());
                                                    s_start.set(start_v.clone());
                                                    s_end.set("".to_owned());
                                                    s_rent.set(rent_v.clone());
                                                    s_deposit.set(deposit_v.clone());
                                                    s_occupants.set(occupants_v.clone());
                                                    s_notes.set(notes_v.clone());
                                                    s_error.set("".to_owned());
                                                    s_open.set(true);
                                                })
                                            },
                                            icon(data: iconify_icon!("lucide:pencil"))
                                            "Edit stay"
                                        )
                                        dropdown_menu_item(
                                            close: Some(&menu),
                                            attrs: attributes! {
                                                @click=$(|_e: Event| {
                                                    t_id.set(id);
                                                    t_name.set(name.clone());
                                                    t_to.set(target_t.clone());
                                                    t_date.set(today_t.clone());
                                                    t_error.set("".to_owned());
                                                    t_open.set(true);
                                                })
                                            },
                                            icon(data: iconify_icon!("lucide:arrow-right-left"))
                                            "Move to another room"
                                        )
                                        dropdown_menu_item(
                                            close: Some(&menu),
                                            attrs: attributes! {
                                                @click=$(|_e: Event| {
                                                    m_id.set(id);
                                                    m_name.set(name.clone());
                                                    m_date.set(today_m.clone());
                                                    m_error.set("".to_owned());
                                                    m_open.set(true);
                                                })
                                            },
                                            icon(data: iconify_icon!("lucide:log-out"))
                                            "Move out"
                                        )
                                        dropdown_menu_separator()
                                        dropdown_menu_item(
                                            close: Some(&menu),
                                            attrs: attributes! {
                                                class="text-destructive hover:bg-destructive/10"
                                                @click=$(|_e: Event| {
                                                    d_id.set(id);
                                                    d_summary.set(summary.clone());
                                                    d_open.set(true);
                                                })
                                            },
                                            icon(data: iconify_icon!("lucide:trash-2"))
                                            "Delete stay"
                                        )
                                    )
                                )
                            }
                        </li>
                    }
                </ul>
            }
        </section>

        // ---- Earlier ----
        if !past.is_empty() {
            <section class="flex flex-col gap-2">
                <h3 class="text-sm font-semibold">"Earlier"</h3>
                <ul class="flex flex-col divide-y rounded-lg border">
                    #[key(stay.stay.id)]
                    for stay in &past {
                        let renter_id = stay.stay.renter_id;
                        let id = stay.stay.id;
                        let name = stay.renter_name.clone();
                        let period = period_label(
                            stay.stay.start_date,
                            stay.stay.end_date,
                        );
                        let terms = terms_line(&stay.stay);
                        let start_v = date_value(stay.stay.start_date);
                        let end_v = date_value(stay.stay.end_date);
                        let rent_v = num_value(stay.stay.monthly_rent);
                        let deposit_v = num_value(stay.stay.deposit);
                        let occupants_v = num_value(stay.stay.occupants);
                        let notes_v = stay.stay.notes.clone().unwrap_or_default();
                        let summary = format!("{} in room {} ({})", name, code, period);
                        let menu = element_id(cx);
                        <li class="flex items-center gap-2 px-3 py-2">
                            <div class="flex min-w-0 flex-1 flex-col">
                                <button
                                    type="button"
                                    class="w-fit cursor-pointer truncate text-left text-sm font-medium underline-offset-4 hover:underline"
                                    @click=$(|_e: Event| {
                                        renter_sel.set(renter_id);
                                        mode.set("renters".to_owned());
                                    })
                                >
                                    (&stay.renter_name)
                                </button>
                                <span class="text-xs text-muted-foreground tabular-nums">
                                    (&period)
                                </span>
                                if !terms.is_empty() {
                                    <span class="text-xs text-muted-foreground tabular-nums">
                                        (&terms)
                                    </span>
                                }
                            </div>
                            if can_manage {
                                dropdown_menu(
                                    dropdown_menu_trigger(
                                        target: &menu,
                                        attrs: attributes! {
                                            aria-label="Stay actions"
                                            class=(topcoat::view::class!(
                                                button_variants(ButtonVariant::Ghost, ButtonSize::Icon),
                                                "[&]:size-8",
                                            ))
                                        },
                                        icon(
                                            data: iconify_icon!("lucide:ellipsis-vertical"),
                                            attrs: attributes! { class="size-4" }
                                        )
                                    )
                                    dropdown_menu_content(
                                        id: &menu,
                                        align: FloatingAlign::End,
                                        attrs: attributes! { class="w-44" },
                                        dropdown_menu_item(
                                            close: Some(&menu),
                                            attrs: attributes! {
                                                @click=$(|_e: Event| {
                                                    s_id.set(id);
                                                    s_name.set(name.clone());
                                                    s_start.set(start_v.clone());
                                                    s_end.set(end_v.clone());
                                                    s_rent.set(rent_v.clone());
                                                    s_deposit.set(deposit_v.clone());
                                                    s_occupants.set(occupants_v.clone());
                                                    s_notes.set(notes_v.clone());
                                                    s_error.set("".to_owned());
                                                    s_open.set(true);
                                                })
                                            },
                                            icon(data: iconify_icon!("lucide:pencil"))
                                            "Edit stay"
                                        )
                                        dropdown_menu_item(
                                            close: Some(&menu),
                                            attrs: attributes! {
                                                class="text-destructive hover:bg-destructive/10"
                                                @click=$(|_e: Event| {
                                                    d_id.set(id);
                                                    d_summary.set(summary.clone());
                                                    d_open.set(true);
                                                })
                                            },
                                            icon(data: iconify_icon!("lucide:trash-2"))
                                            "Delete stay"
                                        )
                                    )
                                )
                            }
                        </li>
                    }
                </ul>
            </section>
        }

        <section class="flex flex-col gap-2">
            <h3 class="text-sm font-semibold">"Recent changes"</h3>
            activity_list(entries: &log, names: &names, compact: true)
        </section>
    </div>

    // ---------------- Room settings ----------------
    dialog(
        open: $(r_open.get()),
        attrs: attributes! {
            id="room-settings-dialog"
            aria-labelledby="room-settings-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !r_saving.get() {
                    r_open.set(false);
                }
            })
            @click=$(|e: Event| if e.target.id == "room-settings-dialog" {
                if !r_saving.get() {
                    r_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-md" },
            dialog_header(
                dialog_title(
                    attrs: attributes! { id="room-settings-title" },
                    "Room "
                    (&code)
                    " settings"
                )
                dialog_description(
                    "Rooms not for rent (owner's use, store, …) are left out of the vacancy counts."
                )
            )
            <div class="flex flex-col gap-4">
                <div class="flex flex-col gap-2">
                    <span class="text-sm font-medium">"Status"</span>
                    <div
                        class="inline-flex w-fit items-center gap-1 rounded-lg border bg-muted/60 p-1"
                        role="group"
                        aria-label="Status"
                    >
                        <button
                            type="button"
                            class=(SEGMENT)
                            :aria-pressed=$(if r_rentable.get() {
                                "true"
                            } else {
                                "false"
                            })
                            @click=$(|_e: Event| r_rentable.set(true))
                        >
                            icon(
                                data: iconify_icon!("lucide:door-open"),
                                attrs: attributes! { class="size-3.5" }
                            )
                            "For rent"
                        </button>
                        <button
                            type="button"
                            class=(SEGMENT)
                            :aria-pressed=$(if r_rentable.get() {
                                "false"
                            } else {
                                "true"
                            })
                            @click=$(|_e: Event| r_rentable.set(false))
                        >
                            icon(
                                data: iconify_icon!("lucide:ban"),
                                attrs: attributes! { class="size-3.5" }
                            )
                            "Not for rent"
                        </button>
                    </div>
                    if !info.current.is_empty() {
                        <p
                            class="text-xs text-muted-foreground"
                            :hidden=$(r_rentable.get())
                        >
                            "People still live here: the room shows as occupied until they move out."
                        </p>
                    }
                </div>
                text_field(
                    id: "room-usage",
                    title: "Used as",
                    value: &r_usage,
                    placeholder: Some("e.g. Store room, family use"),
                    hint: Some("Shown on the plan when the room isn't rented.")
                )
                <div class="flex flex-col gap-1.5">
                    label(
                        attrs: attributes! { for="room-notes" },
                        "Notes"
                        <span class="font-normal text-muted-foreground">
                            " (optional)"
                        </span>
                    )
                    <textarea
                        id="room-notes"
                        rows="3"
                        maxlength="1000"
                        class=(TEXTAREA)
                        :value=$(r_notes.get())
                        @input=$(|e: Event| r_notes.set(e.target.value))
                    ></textarea>
                </div>
            </div>
            form_error(error: &r_error)
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(r_saving.get())
                        @click=$(|_e: Event| r_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(r_saving.get())
                        @click=$(async |_e: Event| {
                            r_saving.set(true);
                            let result = update_room_proc(
                                code_r.clone(),
                                r_rentable.get(),
                                r_usage.get(),
                                r_notes.get(),
                            ).await;
                            r_saving.set(false);
                            if result.is_ok() {
                                r_open.set(false);
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Room updated".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                version.increment();
                            } else {
                                r_error.set(result.unwrap_err());
                            }
                        })
                    },
                    busy_icon(busy: &r_saving, glyph: iconify_icon!("lucide:check"))
                    "Save"
                )
            )
        )
    )

    // ---------------- Add renter ----------------
    dialog(
        open: $(a_open.get()),
        attrs: attributes! {
            id="assign-dialog"
            aria-labelledby="assign-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !a_saving.get() {
                    a_open.set(false);
                }
            })
            @click=$(|e: Event| if e.target.id == "assign-dialog" {
                if !a_saving.get() {
                    a_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-lg" },
            dialog_header(
                dialog_title(
                    attrs: attributes! { id="assign-title" },
                    "Add a renter to room "
                    (&code)
                )
                dialog_description(
                    "Pick someone already listed, or type a new name to add them."
                )
            )
            <form
                id="assign-form"
                class="flex flex-col gap-4"
                @submit=$(|e: Event| e.prevent_default())
            >
                <div
                    class="inline-flex w-fit items-center gap-1 rounded-lg border bg-muted/60 p-1"
                    role="group"
                    aria-label="Renter"
                >
                    <button
                        type="button"
                        class=(SEGMENT)
                        disabled=(!has_choices)
                        :aria-pressed=$(if a_new.get() { "false" } else { "true" })
                        @click=$(|_e: Event| a_new.set(false))
                    >
                        icon(
                            data: iconify_icon!("lucide:users"),
                            attrs: attributes! { class="size-3.5" }
                        )
                        "Existing renter"
                    </button>
                    <button
                        type="button"
                        class=(SEGMENT)
                        :aria-pressed=$(if a_new.get() { "true" } else { "false" })
                        @click=$(|_e: Event| a_new.set(true))
                    >
                        icon(
                            data: iconify_icon!("lucide:user-plus"),
                            attrs: attributes! { class="size-3.5" }
                        )
                        "New renter"
                    </button>
                </div>
                <div class="flex flex-col gap-1.5" :hidden=$(a_new.get())>
                    label(attrs: attributes! { for="assign-renter" }, "Renter")
                    <select
                        id="assign-renter"
                        class=(SELECT)
                        :value=$(a_renter.get())
                        @change=$(|e: Event| a_renter.set(e.target.value))
                    >
                        for (value, text) in &choices {
                            <option value=(value)>(text)</option>
                        }
                    </select>
                </div>
                <div class="grid gap-3 sm:grid-cols-2" :hidden=$(!a_new.get())>
                    text_field(
                        id: "assign-name",
                        title: "Name",
                        value: &a_name,
                        required: true,
                        placeholder: Some("Full name")
                    )
                    text_field(
                        id: "assign-phone",
                        title: "Phone",
                        value: &a_phone,
                        kind: Some("tel"),
                        placeholder: Some("98765 43210")
                    )
                </div>
                text_field(
                    id: "assign-start",
                    title: "Moved in on",
                    value: &a_start,
                    kind: Some("date"),
                    hint: Some("Leave empty if they lived here before records began.")
                )
                terms_fields(
                    prefix: "assign",
                    rent: &a_rent,
                    deposit: &a_deposit,
                    occupants: &a_occupants,
                    notes: &a_notes
                )
            </form>
            form_error(error: &a_error)
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(a_saving.get())
                        @click=$(|_e: Event| a_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(a_saving.get())
                        @click=$(async |_e: Event| {
                            a_saving.set(true);
                            let result = assign_proc(
                                code_a.clone(),
                                if a_new.get() { "0".to_owned() } else { a_renter.get() },
                                a_name.get(),
                                a_phone.get(),
                                a_start.get(),
                                a_rent.get(),
                                a_deposit.get(),
                                a_occupants.get(),
                                a_notes.get(),
                            ).await;
                            a_saving.set(false);
                            if result.is_ok() {
                                a_open.set(false);
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Renter added".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                version.increment();
                            } else {
                                a_error.set(result.unwrap_err());
                            }
                        })
                    },
                    busy_icon(busy: &a_saving, glyph: iconify_icon!("lucide:check"))
                    "Add to room"
                )
            )
        )
    )

    // ---------------- Edit stay ----------------
    dialog(
        open: $(s_open.get()),
        attrs: attributes! {
            id="stay-dialog"
            aria-labelledby="stay-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !s_saving.get() {
                    s_open.set(false);
                }
            })
            @click=$(|e: Event| if e.target.id == "stay-dialog" {
                if !s_saving.get() {
                    s_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-lg" },
            dialog_header(
                dialog_title(attrs: attributes! { id="stay-title" }, "Edit stay")
                dialog_description(
                    $(s_name.get())
                    " in room "
                    (&code)
                )
            )
            <div class="flex flex-col gap-4">
                <div class="grid grid-cols-2 gap-3">
                    text_field(
                        id: "stay-start",
                        title: "From",
                        value: &s_start,
                        kind: Some("date"),
                        hint: Some("Empty = before records")
                    )
                    text_field(
                        id: "stay-end",
                        title: "To",
                        value: &s_end,
                        kind: Some("date"),
                        hint: Some("Empty = still here")
                    )
                </div>
                terms_fields(
                    prefix: "stay",
                    rent: &s_rent,
                    deposit: &s_deposit,
                    occupants: &s_occupants,
                    notes: &s_notes
                )
            </div>
            form_error(error: &s_error)
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(s_saving.get())
                        @click=$(|_e: Event| s_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(s_saving.get())
                        @click=$(async |_e: Event| {
                            s_saving.set(true);
                            let result = update_stay_proc(
                                s_id.get(),
                                s_start.get(),
                                s_end.get(),
                                s_rent.get(),
                                s_deposit.get(),
                                s_occupants.get(),
                                s_notes.get(),
                            ).await;
                            s_saving.set(false);
                            if result.is_ok() {
                                s_open.set(false);
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Stay updated".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                version.increment();
                            } else {
                                s_error.set(result.unwrap_err());
                            }
                        })
                    },
                    busy_icon(busy: &s_saving, glyph: iconify_icon!("lucide:check"))
                    "Save"
                )
            )
        )
    )

    // ---------------- Move out ----------------
    dialog(
        open: $(m_open.get()),
        attrs: attributes! {
            id="move-out-dialog"
            aria-labelledby="move-out-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !m_saving.get() {
                    m_open.set(false);
                }
            })
            @click=$(|e: Event| if e.target.id == "move-out-dialog" {
                if !m_saving.get() {
                    m_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-md" },
            dialog_header(
                dialog_title(attrs: attributes! { id="move-out-title" }, "Move out")
                dialog_description(
                    <span class="font-medium text-foreground">$(m_name.get())</span>
                    " leaves room "
                    (&code)
                    ". The stay is kept in the history."
                )
            )
            text_field(
                id: "move-out-date",
                title: "Last day",
                value: &m_date,
                kind: Some("date"),
                required: true
            )
            form_error(error: &m_error)
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(m_saving.get())
                        @click=$(|_e: Event| m_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(m_saving.get())
                        @click=$(async |_e: Event| {
                            m_saving.set(true);
                            let result = end_stay_proc(m_id.get(), m_date.get()).await;
                            m_saving.set(false);
                            if result.is_ok() {
                                m_open.set(false);
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Moved out".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                version.increment();
                            } else {
                                m_error.set(result.unwrap_err());
                            }
                        })
                    },
                    busy_icon(busy: &m_saving, glyph: iconify_icon!("lucide:log-out"))
                    "Move out"
                )
            )
        )
    )

    // ---------------- Move to another room ----------------
    dialog(
        open: $(t_open.get()),
        attrs: attributes! {
            id="transfer-dialog"
            aria-labelledby="transfer-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !t_saving.get() {
                    t_open.set(false);
                }
            })
            @click=$(|e: Event| if e.target.id == "transfer-dialog" {
                if !t_saving.get() {
                    t_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-md" },
            dialog_header(
                dialog_title(
                    attrs: attributes! { id="transfer-title" },
                    "Move to another room"
                )
                dialog_description(
                    <span class="font-medium text-foreground">$(t_name.get())</span>
                    " leaves room "
                    (&code)
                    " that day and starts a new stay with the same rent, deposit and people."
                )
            )
            if targets.is_empty() {
                <p class="text-sm text-muted-foreground">
                    "There is no other room for rent."
                </p>
            } else {
                <div class="flex flex-col gap-1.5">
                    label(attrs: attributes! { for="transfer-to" }, "New room")
                    <select
                        id="transfer-to"
                        class=(SELECT)
                        :value=$(t_to.get())
                        @change=$(|e: Event| t_to.set(e.target.value))
                    >
                        for (value, text) in &targets {
                            <option value=(value)>(text)</option>
                        }
                    </select>
                </div>
            }
            text_field(
                id: "transfer-date",
                title: "Moving day",
                value: &t_date,
                kind: Some("date"),
                required: true
            )
            form_error(error: &t_error)
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(t_saving.get())
                        @click=$(|_e: Event| t_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(t_saving.get())
                        @click=$(async |_e: Event| {
                            t_saving.set(true);
                            let result = transfer_proc(
                                t_id.get(),
                                t_to.get(),
                                t_date.get(),
                            ).await;
                            t_saving.set(false);
                            if result.is_ok() {
                                t_open.set(false);
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Room changed".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                room_sel.set(t_to.get());
                                version.increment();
                            } else {
                                t_error.set(result.unwrap_err());
                            }
                        })
                    },
                    busy_icon(
                        busy: &t_saving,
                        glyph: iconify_icon!("lucide:arrow-right-left")
                    )
                    "Move"
                )
            )
        )
    )

    // ---------------- Delete stay ----------------
    alert_dialog(
        open: $(d_open.get()),
        attrs: attributes! {
            id="stay-delete-dialog"
            aria-labelledby="stay-delete-title"
            aria-describedby="stay-delete-description"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !d_saving.get() {
                    d_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-md" },
            dialog_header(
                dialog_title(
                    attrs: attributes! { id="stay-delete-title" },
                    "Delete this stay?"
                )
                dialog_description(
                    attrs: attributes! { id="stay-delete-description" },
                    <span class="font-medium text-foreground">$(d_summary.get())</span>
                    ". Use this for stays entered by mistake; to record someone leaving, use Move out."
                )
            )
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(d_saving.get())
                        @click=$(|_e: Event| d_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    variant: ButtonVariant::Destructive,
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(d_saving.get())
                        @click=$(async |_e: Event| {
                            d_saving.set(true);
                            let result = delete_stay_proc(d_id.get()).await;
                            d_saving.set(false);
                            d_open.set(false);
                            if result.is_ok() {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Stay deleted".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                version.increment();
                            } else {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "error".to_owned(),
                                        title: "Could not delete".to_owned(),
                                        description: result.unwrap_err(),
                                    },
                                );
                            }
                        })
                    },
                    busy_icon(busy: &d_saving, glyph: iconify_icon!("lucide:trash-2"))
                    "Delete"
                )
            )
        )
    )
}
.boxed())
}

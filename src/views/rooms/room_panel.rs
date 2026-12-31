//! The side panel for the selected room (`room_sel`): its state, who lives
//! there now, past stays and recent activity. Admins and adders also get:
//!
//! - **Add renter**: an existing renter or a new one (created on the spot, with
//!   an opening balance), with an optional start date (empty = since before
//!   records), the first billed month and terms.
//! - Per current stay: edit, change the rent from a month on, move to another
//!   room (ends this stay and starts one there on the same day), move out, delete
//!   (for mistakes).
//! - **Room settings**: for rent or not, what the room is used for, the default
//!   rent, notes.
//!
//! Months left empty in "Move out" and "Move to another room" are worked out on
//! the server from the date (and never bill a month for both rooms).

use std::collections::HashMap;

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, procedure, record, shard, signal},
  view::{View, ViewExt, attributes, component, element_id, view},
};

use crate::components::app_header::initials;
use crate::components::button::{ButtonSize, ButtonVariant, button, button_variants};
use crate::components::dropdown_menu::{
  dropdown_menu, dropdown_menu_content, dropdown_menu_item, dropdown_menu_separator,
  dropdown_menu_trigger,
};
use crate::components::empty::empty;
use crate::components::floating::FloatingAlign;
use crate::components::form_dialog::{Tone, form_dialog, submit};
use crate::components::input::input;
use crate::components::label::label;
use crate::components::segments::{Choice, switch};
use crate::components::toast::Toast;
use crate::entities::{renter_phones, tenancies};
use crate::features::audit::Actor;
use crate::features::auth::{require_access, require_adder, require_admin, user_names};
use crate::features::billing::{default_billing_end_month, month_of};
use crate::features::floor_plan::floor_name;
use crate::features::lang::{date_label, shown};
use crate::features::records::{default_month, inr, today};
use crate::features::rooms::{
  self, ActivityScope, AssignInput, RoomInput, RoomState, StayInput, TermsInput, period_text,
};
use crate::state::AppState;
use crate::views::rooms::activity::activity_list;
use crate::views::rooms::widgets::{
  Answer, address_field, billing_label, date_value, money_field, notes_field, num_value,
  opening_balance_field, phone_search_fields, phones_summary, rent_history, rent_text,
  select_field, squash, state_badge, state_icon, terms_fields, text_field,
};
use crate::{t, tr};

// ---------------------------------------------------------------------------
// Procedures (own endpoints: always re-check access)
// ---------------------------------------------------------------------------

#[procedure]
async fn update_room_proc(
  cx: &Cx,
  code: String,
  rentable: bool,
  usage: String,
  default_rent: String,
  notes: String,
) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let input = RoomInput {
    rentable,
    usage,
    notes,
    default_rent,
  };
  let done = rooms::update_room(db, Actor::from_viewer(viewer), &code, &input).await;
  Ok(shown(cx, done))
}

#[record]
#[derive(Clone, Debug, Default)]
struct AssignNewRenter {
  name: String,
  phone: String,
  phone_label: String,
  address: String,
  opening_balance: String,
}

#[procedure]
#[allow(clippy::too_many_arguments)]
async fn assign_proc(
  cx: &Cx,
  code: String,
  renter_id: String,
  new_renter: AssignNewRenter,
  start: String,
  billing_start_month: String,
  rent: String,
  deposit: String,
  occupants: String,
  notes: String,
) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  // "0" is a new renter; empty means nobody was picked from the list.
  if renter_id.trim().is_empty() {
    return Ok(Err(tr!(cx, assign_pick)));
  }
  let db = &context::<AppState>(cx).db;
  let input = AssignInput {
    room_code: code,
    renter_id: renter_id.trim().parse().unwrap_or(0).max(0),
    new_name: new_renter.name,
    new_phone: new_renter.phone,
    new_phone_label: new_renter.phone_label,
    new_address: new_renter.address,
    new_opening_balance: new_renter.opening_balance,
    start,
    billing_start_month,
    terms: TermsInput {
      monthly_rent: rent,
      deposit,
      occupants,
      notes,
    },
  };
  let done = rooms::assign(db, Actor::from_viewer(viewer), &input).await;
  Ok(shown(cx, done))
}

#[procedure]
#[allow(clippy::too_many_arguments)]
async fn update_stay_proc(
  cx: &Cx,
  id: i32,
  start: String,
  end: String,
  billing_start_month: String,
  billing_end_month: String,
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
    billing_start_month,
    billing_end_month,
    terms: TermsInput {
      monthly_rent: rent,
      deposit,
      occupants,
      notes,
    },
  };
  let done = rooms::update_stay(db, Actor::from_viewer(viewer), id, &input).await;
  Ok(shown(cx, done))
}

#[procedure]
async fn end_stay_proc(cx: &Cx, id: i32, date: String, billing_end: String) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let done = rooms::end_stay(db, Actor::from_viewer(viewer), id, &date, &billing_end).await;
  Ok(shown(cx, done))
}

#[procedure]
#[allow(clippy::too_many_arguments)]
async fn transfer_proc(
  cx: &Cx,
  id: i32,
  to: String,
  date: String,
  old_billing_end: String,
  new_billing_start: String,
  new_rent: String,
) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let done = rooms::transfer(
    db,
    Actor::from_viewer(viewer),
    id,
    &to,
    &date,
    &old_billing_end,
    &new_billing_start,
    &new_rent,
  )
  .await;
  Ok(shown(cx, done))
}

#[procedure]
async fn set_rent_change_proc(
  cx: &Cx,
  stay_id: i32,
  effective_month: String,
  new_rent: String,
  reason: String,
) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let done = rooms::set_rent_change(
    db,
    Actor::from_viewer(viewer),
    stay_id,
    &effective_month,
    &new_rent,
    &reason,
  )
  .await;
  Ok(shown(cx, done))
}

#[procedure]
async fn delete_rent_change_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_admin(cx).await?;
  let db = &context::<AppState>(cx).db;
  let done = rooms::delete_rent_change(db, Actor::from_viewer(viewer), id).await;
  Ok(shown(cx, done))
}

#[procedure]
async fn delete_stay_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_admin(cx).await?;
  let db = &context::<AppState>(cx).db;
  let done = rooms::delete_stay(db, Actor::from_viewer(viewer), id).await;
  Ok(shown(cx, done))
}

// ---------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------

/// Rent now · deposit · people, for a stay.
fn terms_line(cx: &Cx, stay: &rooms::Stay) -> String {
  let mut parts = vec![tr!(cx, rent_per_month, amount: inr(stay.current_rent.into()))];
  if let Some(deposit) = stay.stay.deposit {
    parts.push(tr!(cx, stay_deposit, amount: inr(deposit.into())));
  }
  if let Some(count) = stay.stay.occupants {
    parts.push(tr!(cx, stay_people, count));
  }
  parts.join(" · ")
}

/// Suggested month for a rent change: this month, within what the stay is billed.
fn change_month(stay: &tenancies::Model) -> String {
  let mut month = month_of(today());
  if let Some(end) = &stay.billing_end_month {
    month = month.min(end.trim().to_owned());
  }
  month.max(stay.billing_start_month.trim().to_owned())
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

/// A renter's name; a click opens them on the Renters tab, also in the address so
/// that a reload stays there.
#[component]
async fn renter_link(
  cx: &Cx,
  id: i32,
  name: &str,
  renter_sel: &Signal<i32>,
  mode: &Signal<String>,
) -> Result<impl View> {
  Ok(view! {
    <button
        type="button"
        class="w-fit max-w-full cursor-pointer truncate text-left font-medium underline-offset-4 hover:underline"
        @click=$(|_e: Event| {
            renter_sel.set(id);
            mode.set("renters".to_owned());
            let _js = raw!(
                "window.history.replaceState(null, '', '/rooms?view=renters&renter=' + encodeURIComponent(${id}.toString()))",
                (),
            );
        })
    >
        (name)
    </button>
})
}

/// Someone who can be added to the room.
struct Candidate {
  id: String,
  name: String,
  /// The primary number and how many more there are.
  phones: Option<String>,
  rooms: Vec<String>,
  /// Shown when they have no room now.
  no_room: String,
  /// What the search looks in, see [`search_text`].
  haystack: String,
}

impl Candidate {
  fn new(cx: &Cx, row: &rooms::RenterRow) -> Self {
    let rooms: Vec<String> = row
      .rooms
      .iter()
      .map(|code| tr!(cx, room_name, code))
      .collect();
    Self {
      id: row.renter.id.to_string(),
      haystack: search_text(&row.renter.name, &row.phones, &rooms),
      name: row.renter.name.clone(),
      phones: phones_summary(&row.phones),
      rooms,
      no_room: if row.has_stays {
        tr!(cx, renters_filter, filter: "past")
      } else {
        tr!(cx, assign_no_room)
      },
    }
  }

  /// `Ram Kumar · 98765 43210 · Room 03`
  fn summary(&self) -> String {
    let mut parts = vec![self.name.as_str()];
    parts.extend(self.phones.as_deref());
    if self.rooms.is_empty() {
      parts.push(&self.no_room);
    }
    parts.extend(self.rooms.iter().map(String::as_str));
    parts.join(" · ")
  }
}

/// One line per field (the name, every phone number and label, the rooms), each
/// [`squash`]ed like the browser does to the query ([`matches`]). A query, having no
/// line breaks, matches within one.
fn search_text(name: &str, phones: &[renter_phones::Model], rooms: &[String]) -> String {
  let fields = std::iter::once(name)
    .chain(phone_search_fields(phones))
    .chain(rooms.iter().map(String::as_str));
  fields.map(squash).collect::<Vec<_>>().join("\n")
}

/// Whether `text` (from [`search_text`]) contains the query, compared to `wanted`:
/// `:hidden` needs "doesn't match" for a row and "matches" for the empty message.
fn matches(search: &Signal<String>, text: String, wanted: bool) -> topcoat::runtime::Expr<bool> {
  topcoat::runtime::expr!({
    let typed = search.get();
    let query = raw!(
      "new (${typed}.constructor)(${typed}.toString().replace(/\\s+/g, '').toLowerCase())",
      squash(&typed)
    );
    text.contains(query.trim()) == wanted
  })
}

/// The searchable list of existing renters; `value` is the id picked.
#[component]
async fn renter_picker(
  cx: &Cx,
  candidates: &[Candidate],
  value: &Signal<String>,
  /// Text of the picked one, set together with `value`.
  picked: &Signal<String>,
  search: &Signal<String>,
) -> Result<impl View> {
  let everyone = candidates
    .iter()
    .map(|c| c.haystack.as_str())
    .collect::<Vec<_>>()
    .join("\n");
  Ok(view! {
    label(
        attrs: attributes! { for="assign-renter-search" },
        (t!(record_field, field: "renter"))
    )
    <div class="relative">
        icon(
            data: iconify_icon!("lucide:search"),
            attrs: attributes! {
                class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground"
            }
        )
        input(
            attrs: attributes! {
                id="assign-renter-search"
                type="search"
                class="pl-9"
                placeholder=(t!(assign_search))
                autocomplete="off"
                :value=$(search.get())
                @input=$(|e: Event| search.set(e.target.value))
            }
        )
    </div>
    <div
        role="group"
        aria-label=(t!(home_link, link: "renters"))
        class="max-h-52 divide-y overflow-y-auto rounded-lg border bg-background/60"
    >
        #[key(&candidate.id)]
        for candidate in candidates {
            let id = candidate.id.clone();
            let id_pressed = id.clone();
            let id_check = id.clone();
            let haystack = candidate.haystack.clone();
            let summary = candidate.summary();
            <button
                type="button"
                class="flex w-full cursor-pointer items-center gap-3 px-3 py-2 text-left transition-colors outline-none hover:bg-muted/50 focus-visible:bg-muted aria-pressed:bg-primary/10"
                :hidden=(matches(search, haystack, false))
                :aria-pressed=$(if value.get() == id_pressed { "true" } else { "false" })
                @click=$(|_e: Event| {
                    value.set(id.clone());
                    picked.set(summary.clone());
                })
            >
                <span
                    class="inline-flex size-8 shrink-0 items-center justify-center rounded-full bg-primary/10 text-xs font-semibold text-primary"
                >
                    (initials(&candidate.name))
                </span>
                <span class="flex min-w-0 flex-1 flex-col gap-0.5">
                    <span class="truncate text-sm font-medium">(&candidate.name)</span>
                    <span
                        class="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground"
                    >
                        if let Some(phones) = &candidate.phones {
                            <span class="tabular-nums">(phones)</span>
                        }
                        for room in &candidate.rooms {
                            <span
                                class="rounded-md border border-primary/30 bg-primary/10 px-1.5 font-medium text-primary tabular-nums"
                            >
                                (room)
                            </span>
                        }
                        if candidate.rooms.is_empty() {
                            <span class="rounded-md border bg-muted px-1.5 font-medium">
                                (&candidate.no_room)
                            </span>
                        }
                    </span>
                </span>
                <span class="contents" :hidden=$(value.get() != id_check)>
                    icon(
                        data: iconify_icon!("lucide:check"),
                        attrs: attributes! { class="size-4 shrink-0 text-primary" }
                    )
                </span>
            </button>
        }
        <p
            class="px-3 py-4 text-center text-sm text-muted-foreground"
            :hidden=(matches(search, everyone, true))
        >
            (t!(assign_no_match))
        </p>
    </div>
    <p class="text-xs text-muted-foreground" :hidden=$(!value.get().is_empty())>
        (t!(assign_pick))
    </p>
    <p
        class="inline-flex w-fit max-w-full items-center gap-1.5 rounded-md border border-primary/30 bg-primary/10 px-2 py-1 text-xs font-medium text-primary"
        :hidden=$(value.get().is_empty())
    >
        icon(
            data: iconify_icon!("lucide:user-round-check"),
            attrs: attributes! { class="size-3.5 shrink-0" }
        )
        <span class="truncate">$(picked.get())</span>
    </p>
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
  let is_admin = viewer.access.is_admin();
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
    Err(e) => (Some(e.text(cx)), None),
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
  let r_default = signal(cx, String::new);
  let r_notes = signal(cx, String::new);
  // Add renter.
  let a_open = signal(cx, || false);
  let a_saving = signal(cx, || false);
  let a_error = signal(cx, String::new);
  let a_new = signal(cx, || false);
  let a_renter = signal(cx, String::new);
  let a_picked = signal(cx, String::new);
  let a_search = signal(cx, String::new);
  let a_name = signal(cx, String::new);
  let a_phone = signal(cx, String::new);
  let a_phone_label = signal(cx, String::new);
  let a_address = signal(cx, String::new);
  let a_opening = signal(cx, String::new);
  let a_start = signal(cx, String::new);
  let a_billing_start = signal(cx, String::new);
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
  let s_billing_start = signal(cx, String::new);
  let s_billing_end = signal(cx, String::new);
  let s_rent = signal(cx, String::new);
  let s_deposit = signal(cx, String::new);
  let s_occupants = signal(cx, String::new);
  let s_notes = signal(cx, String::new);
  // Change rent.
  let c_open = signal(cx, || false);
  let c_saving = signal(cx, || false);
  let c_error = signal(cx, String::new);
  let c_id = signal(cx, || 0i32);
  let c_name = signal(cx, String::new);
  let c_now = signal(cx, String::new);
  let c_month = signal(cx, String::new);
  let c_rent = signal(cx, String::new);
  let c_reason = signal(cx, String::new);
  // Remove a rent change.
  let cx_open = signal(cx, || false);
  let cx_saving = signal(cx, || false);
  let cx_id = signal(cx, || 0i32);
  let cx_title = signal(cx, String::new);
  // Move out.
  let m_open = signal(cx, || false);
  let m_saving = signal(cx, || false);
  let m_error = signal(cx, String::new);
  let m_id = signal(cx, || 0i32);
  let m_name = signal(cx, String::new);
  let m_date = signal(cx, String::new);
  let m_billing_end = signal(cx, String::new);
  // Move to another room.
  let t_open = signal(cx, || false);
  let t_saving = signal(cx, || false);
  let t_error = signal(cx, String::new);
  let t_id = signal(cx, || 0i32);
  let t_name = signal(cx, String::new);
  let t_to = signal(cx, String::new);
  let t_date = signal(cx, String::new);
  let t_old_end = signal(cx, String::new);
  let t_new_start = signal(cx, String::new);
  let t_rent = signal(cx, String::new);
  // Delete stay.
  let d_open = signal(cx, || false);
  let d_saving = signal(cx, || false);
  let d_id = signal(cx, || 0i32);
  let d_summary = signal(cx, String::new);

  let Some((info, stays)) = detail else {
    let load_failed = tr!(cx, room_load_failed);
    let pick_title = tr!(cx, rooms_err_pick_room);
    let pick_hint = tr!(cx, room_pick_hint);
    let none_title = tr!(cx, room_none);
    let none_hint = tr!(cx, room_none_hint);
    return Ok(
      view! {
        <div class="rounded-xl border bg-card shadow-xs">
            if let Some(error) = &error {
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: &load_failed,
                    description: Some(error.as_str())
                )
            } else if code.is_empty() {
                empty(
                    icon_data: iconify_icon!("lucide:mouse-pointer-click"),
                    title: &pick_title,
                    description: Some(pick_hint.as_str())
                )
            } else {
                empty(
                    icon_data: iconify_icon!("lucide:search-x"),
                    title: &none_title,
                    description: Some(none_hint.as_str())
                )
            }
        </div>
    }
      .boxed(),
    );
  };

  let room_state = info.state();
  let rentable = info.room.rentable;
  let usage_s = info.room.usage.clone().unwrap_or_default();
  let notes_s = info.room.notes.clone().unwrap_or_default();
  let default_rent_r = num_value(info.room.default_rent);
  let default_rent_a = default_rent_r.clone();
  let default_rent_text = rent_text(cx, info.room.default_rent.map(i64::from));
  let billing_from = default_month(today());
  let billing_floor = billing_from.clone();
  let in_room: Vec<i32> = info.current.iter().map(|s| s.stay.renter_id).collect();
  let candidates: Vec<Candidate> = all_renters
    .iter()
    .filter(|r| !in_room.contains(&r.renter.id))
    .map(|row| Candidate::new(cx, row))
    .collect();
  let has_candidates = !candidates.is_empty();
  let other_rooms: Vec<_> = other_rooms
    .iter()
    .filter(|r| r.room.rentable && r.room.code != code)
    .collect();
  let targets: Vec<(String, String)> = other_rooms
    .iter()
    .map(|r| {
      let text = tr!(
        cx,
        transfer_target,
        code: r.room.code.as_str(),
        state: r.state().slug(),
        count: r.current.len(),
      );
      (r.room.code.clone(), text)
    })
    .collect();
  // A vacant room if there is one.
  let first_target = other_rooms
    .iter()
    .find(|r| r.state() == RoomState::Vacant)
    .or(other_rooms.first())
    .map(|r| r.room.code.clone())
    .unwrap_or_default();
  let past: Vec<rooms::Stay> = stays
    .into_iter()
    .filter(|s| s.stay.end_date.is_some())
    .collect();
  let title = tr!(cx, room_name, code: code.as_str());
  let floor = floor_name(cx, &code);
  // Dialog texts passed as `&str` props or captured by the buttons.
  let l_save = tr!(cx, common_save);
  let l_room_updated = tr!(cx, room_updated);
  let l_status = tr!(cx, rooms_col_status);
  let l_for_rent = tr!(cx, room_for_rent);
  let l_not_for_rent = tr!(cx, room_state, state: "not_rentable");
  let l_usage = tr!(cx, room_usage);
  let l_usage_example = tr!(cx, room_usage.placeholder);
  let l_usage_hint = tr!(cx, room_usage.hint);
  let l_default_rent = tr!(cx, rooms_field, what: "default_rent");
  let l_default_rent_hint = tr!(cx, room_default_rent_hint);
  let l_add_to_room = tr!(cx, assign_submit);
  let l_renter_added = tr!(cx, renters_added);
  let l_renter = tr!(cx, record_field, field: "renter");
  let l_existing = tr!(cx, assign_existing);
  let l_new_renter = tr!(cx, renters_new);
  let l_name = tr!(cx, rooms_field, what: "name");
  let l_full_name = tr!(cx, field_name_hint);
  let l_phone = tr!(cx, field_phone);
  let l_phone_label = tr!(cx, rooms_field, what: "phone_label");
  let l_phone_label_hint = tr!(cx, field_phone_label_hint);
  let l_moved_in = tr!(cx, assign_start);
  let l_moved_in_hint = tr!(cx, assign_start.hint);
  let l_billing_starts = tr!(cx, assign_billing_start);
  let l_billing_starts_hint = tr!(cx, assign_billing_start.hint);
  let l_stay_updated = tr!(cx, stay_updated);
  let l_from = tr!(cx, stay_from);
  let l_from_hint = tr!(cx, stay_from.hint);
  let l_to = tr!(cx, stay_to);
  let l_to_hint = tr!(cx, stay_to.hint);
  let l_billing_from = tr!(cx, stay_billing_from);
  let l_billing_from_hint = tr!(cx, stay_billing_from.hint);
  let l_billing_until = tr!(cx, stay_billing_until);
  let l_billing_until_hint = tr!(cx, stay_billing_until.hint);
  let l_starting_rent = tr!(cx, stay_starting_rent);
  let l_starting_rent_hint = tr!(cx, stay_starting_rent.hint);
  let l_rent_changed = tr!(cx, rent_change_done);
  let l_from_month = tr!(cx, rent_change_from);
  let l_new_rent = tr!(cx, rooms_field, what: "new_rent");
  let l_reason = tr!(cx, rooms_field, what: "reason");
  let l_reason_example = tr!(cx, rent_change_reason_hint);
  let l_remove = tr!(cx, common_remove);
  let l_change_removed = tr!(cx, rent_change_removed);
  let l_remove_failed = tr!(cx, users_remove_failed);
  let l_move_out = tr!(cx, stay_move_out);
  let l_moved_out = tr!(cx, move_out_done);
  let l_last_day = tr!(cx, move_out_last_day);
  let l_last_billed = tr!(cx, move_out_last_billed);
  let l_last_billed_hint = tr!(cx, move_out_last_billed.hint);
  let l_move = tr!(cx, transfer_submit);
  let l_room_changed = tr!(cx, transfer_done);
  let l_new_room = tr!(cx, transfer_new_room);
  let l_moving_day = tr!(cx, transfer_day);
  let l_old_until = tr!(cx, transfer_old_until);
  let l_old_until_hint = tr!(cx, transfer_old_until.hint);
  let l_new_from = tr!(cx, transfer_new_from);
  let l_new_from_hint = tr!(cx, transfer_new_from.hint);
  let l_new_rent_hint = tr!(cx, transfer_same_rent);
  let l_delete = tr!(cx, common_delete);
  let l_stay_deleted = tr!(cx, stay_deleted);
  let l_delete_failed = tr!(cx, common_delete_failed);
  let code_a = code.clone();
  let code_r = code.clone();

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
                    if let Some(rent) = &default_rent_text {
                        <span class="tabular-nums">
                            "· "
                            (t!(room_default_rent, rent: rent.as_str()))
                        </span>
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
                            r_default.set(default_rent_r.clone());
                            r_notes.set(notes_s.clone());
                            r_error.set("".to_owned());
                            r_open.set(true);
                        })
                    },
                    icon(
                        data: iconify_icon!("lucide:settings-2"),
                        attrs: attributes! { class="size-3.5" }
                    )
                    (t!(room_settings))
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
                <h3 class="text-sm font-semibold">
                    (t!(renters_filter, filter: "current"))
                </h3>
                if can_manage {
                    if rentable {
                        button(
                            size: ButtonSize::Sm,
                            attrs: attributes! {
                                type="button"
                                class="gap-1.5"
                                @click=$(|_e: Event| {
                                    a_new.set(!has_candidates);
                                    a_renter.set("".to_owned());
                                    a_picked.set("".to_owned());
                                    a_search.set("".to_owned());
                                    a_name.set("".to_owned());
                                    a_phone.set("".to_owned());
                                    a_phone_label.set("".to_owned());
                                    a_address.set("".to_owned());
                                    a_opening.set("".to_owned());
                                    a_start.set("".to_owned());
                                    a_billing_start.set(billing_from.clone());
                                    a_rent.set(default_rent_a.clone());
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
                            (t!(renters_add))
                        )
                    }
                }
            </div>
            if info.current.is_empty() {
                <p
                    class="rounded-lg border border-dashed px-3 py-4 text-center text-sm text-muted-foreground"
                >
                    if rentable {
                        (t!(room_nobody))
                    } else {
                        (t!(room_not_for_rent))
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
                            || tr!(cx, stay_since_before),
                            |d| tr!(cx, stay_since, date: date_label(cx, d)),
                        );
                        let terms = terms_line(cx, stay);
                        let start_v = date_value(stay.stay.start_date);
                        let rent_v = stay.stay.monthly_rent.to_string();
                        let billing = billing_label(cx, &stay.stay);
                        let billing_start_v = stay
                            .stay
                            .billing_start_month
                            .trim()
                            .to_owned();
                        let billing_end_v = stay
                            .stay
                            .billing_end_month
                            .as_deref()
                            .unwrap_or("")
                            .trim()
                            .to_owned();
                        let now_v = tr!(cx, rent_per_month, amount: inr(stay.current_rent.into()));
                        let month_c = change_month(&stay.stay);
                        let deposit_v = num_value(stay.stay.deposit);
                        let occupants_v = num_value(stay.stay.occupants);
                        let notes_v = stay.stay.notes.clone().unwrap_or_default();
                        let summary = tr!(
                            cx,
                            stay_summary,
                            name: name.as_str(),
                            code: code.as_str(),
                            period: period_text(cx, stay.stay.start_date, None),
                        );
                        let name_c = name.clone();
                        let current_t = stay.current_rent.to_string();
                        let end_m = default_billing_end_month(
                            today(),
                            &stay.stay.billing_start_month,
                        );
                        let today_m = today_s.clone();
                        let today_t = today_s.clone();
                        let target_t = first_target.clone();
                        let menu = element_id(cx);
                        <li
                            class="flex items-start gap-3 rounded-lg border bg-background/60 p-3"
                        >
                            <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                                renter_link(
                                    id: renter_id,
                                    name: &stay.renter_name,
                                    renter_sel: &renter_sel,
                                    mode: &mode
                                )
                                <span class="text-xs text-muted-foreground">(&since)</span>
                                <span class="text-xs text-muted-foreground tabular-nums">
                                    (&terms)
                                </span>
                                <span class="text-xs text-muted-foreground tabular-nums">
                                    (&billing)
                                </span>
                                rent_history(
                                    start_rent: stay.stay.monthly_rent,
                                    changes: &stay.rent_changes,
                                    delete: is_admin.then_some((&cx_id, &cx_title, &cx_open))
                                )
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
                                            aria-label=(t!(stay_actions))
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
                                                    s_billing_start.set(billing_start_v.clone());
                                                    s_billing_end.set(billing_end_v.clone());
                                                    s_rent.set(rent_v.clone());
                                                    s_deposit.set(deposit_v.clone());
                                                    s_occupants.set(occupants_v.clone());
                                                    s_notes.set(notes_v.clone());
                                                    s_error.set("".to_owned());
                                                    s_open.set(true);
                                                })
                                            },
                                            icon(data: iconify_icon!("lucide:pencil"))
                                            (t!(stay_edit))
                                        )
                                        dropdown_menu_item(
                                            close: Some(&menu),
                                            attrs: attributes! {
                                                @click=$(|_e: Event| {
                                                    c_id.set(id);
                                                    c_name.set(name_c.clone());
                                                    c_now.set(now_v.clone());
                                                    c_month.set(month_c.clone());
                                                    c_rent.set("".to_owned());
                                                    c_reason.set("".to_owned());
                                                    c_error.set("".to_owned());
                                                    c_open.set(true);
                                                })
                                            },
                                            icon(data: iconify_icon!("lucide:trending-up"))
                                            (t!(stay_change_rent))
                                        )
                                        dropdown_menu_item(
                                            close: Some(&menu),
                                            attrs: attributes! {
                                                @click=$(|_e: Event| {
                                                    t_id.set(id);
                                                    t_name.set(name.clone());
                                                    t_to.set(target_t.clone());
                                                    t_date.set(today_t.clone());
                                                    t_old_end.set("".to_owned());
                                                    t_new_start.set("".to_owned());
                                                    t_rent.set(current_t.clone());
                                                    t_error.set("".to_owned());
                                                    t_open.set(true);
                                                })
                                            },
                                            icon(data: iconify_icon!("lucide:arrow-right-left"))
                                            (t!(stay_transfer))
                                        )
                                        dropdown_menu_item(
                                            close: Some(&menu),
                                            attrs: attributes! {
                                                @click=$(|_e: Event| {
                                                    m_id.set(id);
                                                    m_name.set(name.clone());
                                                    m_date.set(today_m.clone());
                                                    m_billing_end.set(end_m.clone());
                                                    m_error.set("".to_owned());
                                                    m_open.set(true);
                                                })
                                            },
                                            icon(data: iconify_icon!("lucide:log-out"))
                                            (t!(stay_move_out))
                                        )
                                        if is_admin {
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
                                                (t!(stay_delete))
                                            )
                                        }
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
                <h3 class="text-sm font-semibold">(t!(stay_earlier))</h3>
                <ul class="flex flex-col divide-y rounded-lg border">
                    #[key(stay.stay.id)]
                    for stay in &past {
                        let renter_id = stay.stay.renter_id;
                        let id = stay.stay.id;
                        let name = stay.renter_name.clone();
                        let period = period_text(
                            cx,
                            stay.stay.start_date,
                            stay.stay.end_date,
                        );
                        let terms = terms_line(cx, stay);
                        let start_v = date_value(stay.stay.start_date);
                        let end_v = date_value(stay.stay.end_date);
                        let rent_v = stay.stay.monthly_rent.to_string();
                        let billing = billing_label(cx, &stay.stay);
                        let billing_start_v = stay
                            .stay
                            .billing_start_month
                            .trim()
                            .to_owned();
                        let billing_end_v = stay
                            .stay
                            .billing_end_month
                            .as_deref()
                            .unwrap_or("")
                            .trim()
                            .to_owned();
                        let now_v = tr!(cx, rent_per_month, amount: inr(stay.current_rent.into()));
                        let month_c = change_month(&stay.stay);
                        let deposit_v = num_value(stay.stay.deposit);
                        let occupants_v = num_value(stay.stay.occupants);
                        let notes_v = stay.stay.notes.clone().unwrap_or_default();
                        let summary = tr!(
                            cx,
                            stay_summary,
                            name: name.as_str(),
                            code: code.as_str(),
                            period: period.as_str(),
                        );
                        let name_c = name.clone();
                        let menu = element_id(cx);
                        <li class="flex items-center gap-2 px-3 py-2">
                            <div class="flex min-w-0 flex-1 flex-col">
                                <div class="flex text-sm">
                                    renter_link(
                                        id: renter_id,
                                        name: &stay.renter_name,
                                        renter_sel: &renter_sel,
                                        mode: &mode
                                    )
                                </div>
                                <span class="text-xs text-muted-foreground tabular-nums">
                                    (&period)
                                </span>
                                <span class="text-xs text-muted-foreground tabular-nums">
                                    (&terms)
                                </span>
                                <span class="text-xs text-muted-foreground tabular-nums">
                                    (&billing)
                                </span>
                                rent_history(
                                    start_rent: stay.stay.monthly_rent,
                                    changes: &stay.rent_changes,
                                    delete: is_admin.then_some((&cx_id, &cx_title, &cx_open))
                                )
                            </div>
                            if can_manage {
                                dropdown_menu(
                                    dropdown_menu_trigger(
                                        target: &menu,
                                        attrs: attributes! {
                                            aria-label=(t!(stay_actions))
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
                                                    s_billing_start.set(billing_start_v.clone());
                                                    s_billing_end.set(billing_end_v.clone());
                                                    s_rent.set(rent_v.clone());
                                                    s_deposit.set(deposit_v.clone());
                                                    s_occupants.set(occupants_v.clone());
                                                    s_notes.set(notes_v.clone());
                                                    s_error.set("".to_owned());
                                                    s_open.set(true);
                                                })
                                            },
                                            icon(data: iconify_icon!("lucide:pencil"))
                                            (t!(stay_edit))
                                        )
                                        dropdown_menu_item(
                                            close: Some(&menu),
                                            attrs: attributes! {
                                                @click=$(|_e: Event| {
                                                    c_id.set(id);
                                                    c_name.set(name_c.clone());
                                                    c_now.set(now_v.clone());
                                                    c_month.set(month_c.clone());
                                                    c_rent.set("".to_owned());
                                                    c_reason.set("".to_owned());
                                                    c_error.set("".to_owned());
                                                    c_open.set(true);
                                                })
                                            },
                                            icon(data: iconify_icon!("lucide:trending-up"))
                                            (t!(stay_change_rent))
                                        )
                                        if is_admin {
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
                                                (t!(stay_delete))
                                            )
                                        }
                                    )
                                )
                            }
                        </li>
                    }
                </ul>
            </section>
        }

        <section class="flex flex-col gap-2">
            <h3 class="text-sm font-semibold">(t!(activity_recent))</h3>
            activity_list(entries: &log, names: &names, compact: true)
        </section>
    </div>

    // Borrowed: the nested `view!`s would move them.
    let (code, s_name, m_name) = (&code, &s_name, &m_name);
    let (t_name, d_summary) = (&t_name, &d_summary);
    let (c_name, c_now, cx_title) = (&c_name, &c_now, &cx_title);

    // ---------------- Room settings ----------------
    form_dialog(
        id: "room-settings-dialog",
        open: &r_open,
        saving: &r_saving,
        error: Some(&r_error),
        title: view! { (t!(room_settings.title, code)) },
        description: view! { (t!(room_settings.text)) },
        submit_text: &l_save,
        glyph: Some(iconify_icon!("lucide:check")),
        submit: attributes! {
            @click=(submit!(
                (r_open, r_saving, toast, version)
                update_room_proc(code_r.clone(), r_rentable.get(), r_usage.get(), r_default.get(), r_notes.get());
                ok l_room_updated;
                error r_error
            ))
        },
        <div class="flex flex-col gap-4">
            <div class="flex flex-col gap-2">
                <span class="text-sm font-medium">(t!(rooms_col_status))</span>
                switch(
                    label: &l_status,
                    value: &r_rentable,
                    choices: [
                        Choice {
                            on: true,
                            glyph: iconify_icon!("lucide:door-open"),
                            text: &l_for_rent,
                            disabled: false,
                        },
                        Choice {
                            on: false,
                            glyph: iconify_icon!("lucide:ban"),
                            text: &l_not_for_rent,
                            disabled: false,
                        },
                    ]
                )
                if !info.current.is_empty() {
                    <p
                        class="text-xs text-muted-foreground"
                        :hidden=$(r_rentable.get())
                    >
                        (t!(room_still_occupied))
                    </p>
                }
            </div>
            text_field(
                id: "room-usage",
                title: &l_usage,
                value: &r_usage,
                placeholder: Some(l_usage_example.as_str()),
                hint: Some(l_usage_hint.as_str())
            )
            money_field(
                id: "room-default-rent",
                title: &l_default_rent,
                value: &r_default,
                hint: Some(l_default_rent_hint.as_str())
            )
            notes_field(id: "room-notes", value: &r_notes, rows: 3)
        </div>
    )

    // ---------------- Add renter ----------------
    form_dialog(
        id: "assign-dialog",
        open: &a_open,
        saving: &a_saving,
        error: Some(&a_error),
        wide: true,
        title: view! { (t!(assign_title, code)) },
        description: view! { (t!(assign_text)) },
        submit_text: &l_add_to_room,
        glyph: Some(iconify_icon!("lucide:check")),
        submit: attributes! {
            @click=(submit!(
                (a_open, a_saving, toast, version)
                assign_proc(
                    code_a.clone(),
                    if a_new.get() { "0".to_owned() } else { a_renter.get() },
                    AssignNewRenter {
                        name: a_name.get(),
                        phone: a_phone.get(),
                        phone_label: a_phone_label.get(),
                        address: a_address.get(),
                        opening_balance: a_opening.get(),
                    },
                    a_start.get(),
                    a_billing_start.get(),
                    a_rent.get(),
                    a_deposit.get(),
                    a_occupants.get(),
                    a_notes.get()
                );
                ok l_renter_added;
                error a_error
            ))
        },
        <form
            id="assign-form"
            class="flex flex-col gap-4"
            @submit=$(|e: Event| e.prevent_default())
        >
            switch(
                label: &l_renter,
                value: &a_new,
                choices: [
                    Choice {
                        on: false,
                        glyph: iconify_icon!("lucide:users"),
                        text: &l_existing,
                        disabled: !has_candidates,
                    },
                    Choice {
                        on: true,
                        glyph: iconify_icon!("lucide:user-plus"),
                        text: &l_new_renter,
                        disabled: false,
                    },
                ]
            )
            <div class="flex flex-col gap-2" :hidden=$(a_new.get())>
                renter_picker(
                    candidates: &candidates,
                    value: &a_renter,
                    picked: &a_picked,
                    search: &a_search
                )
            </div>
            <div class="grid gap-3 sm:grid-cols-2" :hidden=$(!a_new.get())>
                <div class="sm:col-span-2">
                    text_field(
                        id: "assign-name",
                        title: &l_name,
                        value: &a_name,
                        required: true,
                        placeholder: Some(l_full_name.as_str())
                    )
                </div>
                text_field(
                    id: "assign-phone",
                    title: &l_phone,
                    value: &a_phone,
                    kind: Some("tel"),
                    placeholder: Some("98765 43210")
                )
                text_field(
                    id: "assign-phone-label",
                    title: &l_phone_label,
                    value: &a_phone_label,
                    placeholder: Some(l_phone_label_hint.as_str())
                )
                <div class="sm:col-span-2">
                    address_field(id: "assign-address", value: &a_address)
                </div>
                <div class="sm:col-span-2">
                    opening_balance_field(id: "assign-opening", value: &a_opening)
                </div>
            </div>
            <div class="grid gap-3 sm:grid-cols-2">
                // For recent/future move-ins, keep billing start in sync with the move-in month;
                // older move-ins stay on the default tracking start month so past years aren't billed.
                <div
                    @input=$(|e: Event| {
                        let val = e.target.value;
                        let month = raw!(
                            "new (${val}.constructor)(${val}.toString().slice(0, 7))",
                            val.chars().take(7).collect::<String>(),
                        );
                        if month.len() == 7 {
                            if month >= billing_floor {
                                a_billing_start.set(month);
                            }
                        }
                    })
                >
                    text_field(
                        id: "assign-start",
                        title: &l_moved_in,
                        value: &a_start,
                        kind: Some("date"),
                        hint: Some(l_moved_in_hint.as_str())
                    )
                </div>
                text_field(
                    id: "assign-billing-start",
                    title: &l_billing_starts,
                    value: &a_billing_start,
                    kind: Some("month"),
                    placeholder: Some("YYYY-MM"),
                    required: true,
                    hint: Some(l_billing_starts_hint.as_str())
                )
            </div>
            terms_fields(
                prefix: "assign",
                rent: &a_rent,
                deposit: &a_deposit,
                occupants: &a_occupants,
                notes: &a_notes
            )
        </form>
    )

    // ---------------- Edit stay ----------------
    form_dialog(
        id: "stay-dialog",
        open: &s_open,
        saving: &s_saving,
        error: Some(&s_error),
        wide: true,
        title: view! { (t!(stay_edit)) },
        description: view! {
            $(s_name.get())
            (t!(stay_in_room, code))
        },
        submit_text: &l_save,
        glyph: Some(iconify_icon!("lucide:check")),
        submit: attributes! {
            @click=(submit!(
                (s_open, s_saving, toast, version)
                update_stay_proc(
                    s_id.get(),
                    s_start.get(),
                    s_end.get(),
                    s_billing_start.get(),
                    s_billing_end.get(),
                    s_rent.get(),
                    s_deposit.get(),
                    s_occupants.get(),
                    s_notes.get()
                );
                ok l_stay_updated;
                error s_error
            ))
        },
        <div class="flex flex-col gap-4">
            <div class="grid grid-cols-2 gap-3">
                text_field(
                    id: "stay-start",
                    title: &l_from,
                    value: &s_start,
                    kind: Some("date"),
                    hint: Some(l_from_hint.as_str())
                )
                // The last billed month follows from the new date unless typed again.
                <div @input=$(|_e: Event| s_billing_end.set("".to_owned()))>
                    text_field(
                        id: "stay-end",
                        title: &l_to,
                        value: &s_end,
                        kind: Some("date"),
                        hint: Some(l_to_hint.as_str())
                    )
                </div>
                text_field(
                    id: "stay-billing-start",
                    title: &l_billing_from,
                    value: &s_billing_start,
                    kind: Some("month"),
                    placeholder: Some("YYYY-MM"),
                    required: true,
                    hint: Some(l_billing_from_hint.as_str())
                )
                text_field(
                    id: "stay-billing-end",
                    title: &l_billing_until,
                    value: &s_billing_end,
                    kind: Some("month"),
                    placeholder: Some("YYYY-MM"),
                    hint: Some(l_billing_until_hint.as_str())
                )
            </div>
            terms_fields(
                prefix: "stay",
                rent_title: Some(l_starting_rent.as_str()),
                rent_hint: Some(l_starting_rent_hint.as_str()),
                rent: &s_rent,
                deposit: &s_deposit,
                occupants: &s_occupants,
                notes: &s_notes
            )
        </div>
    )

    // ---------------- Change rent ----------------
    form_dialog(
        id: "rent-change-dialog",
        open: &c_open,
        saving: &c_saving,
        error: Some(&c_error),
        title: view! { (t!(stay_change_rent)) },
        description: view! {
            <span class="font-medium text-foreground">$(c_name.get())</span>
            (t!(rent_change_text.middle, code))
            <span class="font-medium text-foreground tabular-nums">$(c_now.get())</span>
            (t!(rent_change_text.after, code))
        },
        submit_text: &l_save,
        glyph: Some(iconify_icon!("lucide:check")),
        submit: attributes! {
            @click=(submit!(
                (c_open, c_saving, toast, version)
                set_rent_change_proc(c_id.get(), c_month.get(), c_rent.get(), c_reason.get());
                ok l_rent_changed;
                error c_error
            ))
        },
        <div class="flex flex-col gap-4">
            <div class="grid grid-cols-2 gap-3">
                text_field(
                    id: "rent-change-month",
                    title: &l_from_month,
                    value: &c_month,
                    kind: Some("month"),
                    placeholder: Some("YYYY-MM"),
                    required: true
                )
                money_field(
                    id: "rent-change-rent",
                    title: &l_new_rent,
                    value: &c_rent,
                    required: true
                )
            </div>
            text_field(
                id: "rent-change-reason",
                title: &l_reason,
                value: &c_reason,
                placeholder: Some(l_reason_example.as_str())
            )
        </div>
    )

    // ---------------- Remove a rent change ----------------
    if is_admin {
        form_dialog(
            id: "rent-change-delete-dialog",
            open: &cx_open,
            saving: &cx_saving,
            alert: true,
            tone: Tone::Danger,
            title: view! { (t!(rent_change_remove.title)) },
            description: view! {
                <span class="font-medium text-foreground">$(cx_title.get())</span>
                (t!(rent_change_remove.text))
            },
            submit_text: &l_remove,
            glyph: Some(iconify_icon!("lucide:trash-2")),
            submit: attributes! {
                @click=(submit!(
                    (cx_open, cx_saving, toast, version)
                    delete_rent_change_proc(cx_id.get());
                    ok l_change_removed;
                    failed l_remove_failed
                ))
            }
        )
    }

    // ---------------- Move out ----------------
    form_dialog(
        id: "move-out-dialog",
        open: &m_open,
        saving: &m_saving,
        error: Some(&m_error),
        title: view! { (t!(stay_move_out)) },
        description: view! {
            <span class="font-medium text-foreground">$(m_name.get())</span>
            (t!(move_out_text, code))
        },
        submit_text: &l_move_out,
        glyph: Some(iconify_icon!("lucide:log-out")),
        submit: attributes! {
            @click=(submit!(
                (m_open, m_saving, toast, version)
                end_stay_proc(m_id.get(), m_date.get(), m_billing_end.get());
                ok l_moved_out;
                error m_error
            ))
        },
        <div class="grid gap-3 sm:grid-cols-2">
            // The last billed month follows from the new date unless typed again.
            <div @input=$(|_e: Event| m_billing_end.set("".to_owned()))>
                text_field(
                    id: "move-out-date",
                    title: &l_last_day,
                    value: &m_date,
                    kind: Some("date"),
                    required: true
                )
            </div>
            text_field(
                id: "move-out-billing-end",
                title: &l_last_billed,
                value: &m_billing_end,
                kind: Some("month"),
                placeholder: Some("YYYY-MM"),
                hint: Some(l_last_billed_hint.as_str())
            )
        </div>
    )

    // ---------------- Move to another room ----------------
    form_dialog(
        id: "transfer-dialog",
        open: &t_open,
        saving: &t_saving,
        error: Some(&t_error),
        title: view! { (t!(stay_transfer)) },
        description: view! {
            <span class="font-medium text-foreground">$(t_name.get())</span>
            (t!(transfer_text, code))
        },
        submit_text: &l_move,
        glyph: Some(iconify_icon!("lucide:arrow-right-left")),
        submit: attributes! {
            @click=(submit!(
                (t_open, t_saving, toast, version)
                transfer_proc(
                    t_id.get(),
                    t_to.get(),
                    t_date.get(),
                    t_old_end.get(),
                    t_new_start.get(),
                    t_rent.get()
                );
                ok l_room_changed;
                error t_error;
                then {
                    let next_room = t_to.get();
                    let view = mode.get();
                    room_sel.set(next_room.clone());
                    let _js = raw!(
                        "window.history.replaceState(null, '', '/rooms?view=' + encodeURIComponent(${view}.toString()) + '&room=' + encodeURIComponent(${next_room}.toString()));",
                        {
                            drop(view);
                            drop(next_room);
                        },
                    );
                }
            ))
        },
        if targets.is_empty() {
            <p class="text-sm text-muted-foreground">(t!(transfer_no_room))</p>
        } else {
            select_field(
                id: "transfer-to",
                title: &l_new_room,
                value: &t_to,
                options: &targets
            )
        }
        text_field(
            id: "transfer-date",
            title: &l_moving_day,
            value: &t_date,
            kind: Some("date"),
            required: true
        )
        <div class="grid grid-cols-2 gap-3">
            text_field(
                id: "transfer-old-end",
                title: &l_old_until,
                value: &t_old_end,
                kind: Some("month"),
                placeholder: Some("YYYY-MM"),
                hint: Some(l_old_until_hint.as_str())
            )
            text_field(
                id: "transfer-new-start",
                title: &l_new_from,
                value: &t_new_start,
                kind: Some("month"),
                placeholder: Some("YYYY-MM"),
                hint: Some(l_new_from_hint.as_str())
            )
        </div>
        money_field(
            id: "transfer-rent",
            title: &l_new_rent,
            value: &t_rent,
            hint: Some(l_new_rent_hint.as_str())
        )
    )

    // ---------------- Delete stay ----------------
    if is_admin {
        form_dialog(
            id: "stay-delete-dialog",
            open: &d_open,
            saving: &d_saving,
            alert: true,
            tone: Tone::Danger,
            title: view! { (t!(stay_delete.title)) },
            description: view! {
                <span class="font-medium text-foreground">$(d_summary.get())</span>
                (t!(stay_delete.text))
            },
            submit_text: &l_delete,
            glyph: Some(iconify_icon!("lucide:trash-2")),
            submit: attributes! {
                @click=(submit!(
                    (d_open, d_saving, toast, version)
                    delete_stay_proc(d_id.get());
                    ok l_stay_deleted;
                    failed l_delete_failed
                ))
            }
        )
    }
}
.boxed())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::views::rooms::widgets::tests::phones;

  #[test]
  fn renter_search_text() {
    let rooms = ["Room 03".to_owned()];
    let phones = phones(&[
      ("98765 43210", None),
      ("+91 91234 56789", Some("Wife WhatsApp")),
    ]);
    let text = search_text("Ram Kumar", &phones, &rooms);
    assert_eq!(
      text,
      "ramkumar\n9876543210\n+919123456789\nwifewhatsapp\nroom03"
    );
    for query in [
      "RAM k",
      "ram kumar",
      "98765 43",
      "9876543210",
      "91234567",
      "wife",
      "Wife Whats",
      "room 03",
      "03",
      " ",
    ] {
      assert!(text.contains(&squash(query)), "{query}");
    }
    assert!(!text.contains(&squash("kumar 98765")));
  }
}

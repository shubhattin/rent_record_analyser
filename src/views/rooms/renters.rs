//! The Renters list: search, current / past / all, and (admins and adders)
//! "New renter" for someone not in a room yet. Who owes or has paid ahead gets a
//! balance badge. Picking a renter opens them in the renter panel.

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, procedure, shard, signal},
  view::{View, attributes, view},
};

use crate::components::app_header::initials;
use crate::components::button::{ButtonSize, button};
use crate::components::empty::empty;
use crate::components::form_dialog::form_dialog;
use crate::components::input::input;
use crate::components::segments::segments;
use crate::components::toast::Toast;
use crate::features::audit::Actor;
use crate::features::auth::{require_access, require_adder};
use crate::features::billing;
use crate::features::lang::{date_label, shown_err};
use crate::features::records::{default_month, today};
use crate::features::rooms::{self, RenterInput};
use crate::state::AppState;
use crate::views::rooms::widgets::{
  balance_badge, phone_search_fields, phones_summary, renter_fields, squash,
};
use crate::{t, tr};

#[procedure]
#[allow(clippy::too_many_arguments)]
async fn create_renter_proc(
  cx: &Cx,
  name: String,
  phone: String,
  phone_label: String,
  dob: String,
  age: String,
  address: String,
  opening_balance: String,
  notes: String,
) -> Result<std::result::Result<i32, String>> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let input = RenterInput {
    name,
    phone,
    phone_label,
    dob,
    age,
    address,
    notes,
    opening_balance,
  };
  let created = rooms::create_renter(db, Actor::from_viewer(viewer), &input).await;
  Ok(shown_err(cx, created.map(|(id, _)| id)))
}

/// Whether the search `text` (trimmed, lowercase) finds this renter: part of the
/// name, address, any of their phone numbers or a phone's label, or a whole room code.
fn found(row: &rooms::RenterRow, text: &str) -> bool {
  let squashed = squash(text);
  row.renter.name.to_lowercase().contains(text)
    || row
      .renter
      .address
      .as_deref()
      .is_some_and(|a| a.to_lowercase().contains(text))
    || phone_search_fields(&row.phones).any(|field| squash(field).contains(&squashed))
    || row.rooms.iter().any(|code| code == text)
}

/// `renters_filter` variants.
const FILTERS: [&str; 3] = ["current", "past", "all"];

#[shard]
pub async fn renters_list(
  cx: &Cx,
  version: Signal<usize>,
  renter_sel: Signal<i32>,
  toast: Signal<Toast>,
) -> Result<impl View> {
  let viewer = require_access(cx).await?;
  let can_manage = viewer.access.can_add();
  let _ = version.get();
  let query = signal(cx, String::new);
  let filter = signal(cx, || "current".to_owned());
  let text: String = query
    .get()
    .trim()
    .chars()
    .take(100)
    .collect::<String>()
    .to_lowercase();
  let wanted = filter.get();
  let db = &context::<AppState>(cx).db;
  let loaded = rooms::renters_list(db).await;
  let error = loaded.as_ref().err().map(|e| e.text(cx));
  let load_failed = tr!(cx, renters_load_failed);
  let no_renters = tr!(cx, renters_empty);
  let no_renters_hint = tr!(cx, renters_empty_hint);
  let no_match = tr!(cx, renters_no_match);
  let no_match_hint = tr!(cx, renters_no_match_hint);
  let filters = FILTERS.map(|filter| (filter, tr!(cx, renters_filter, filter)));
  let filter_label = tr!(cx, renters_show);
  let add_text = tr!(cx, renters_add);
  let added = tr!(cx, renters_added);
  let all = loaded.unwrap_or_default();
  let total = all.len();
  let rows: Vec<rooms::RenterRow> = all
    .into_iter()
    .filter(|r| match wanted.as_str() {
      "current" => !r.rooms.is_empty(),
      "past" => r.rooms.is_empty(),
      _ => true,
    })
    .filter(|r| text.is_empty() || found(r, &text))
    .collect();
  let ledgers = billing::all_renter_ledgers(db, &default_month(today()))
    .await
    .unwrap_or_default();

  // New renter.
  let n_open = signal(cx, || false);
  let n_saving = signal(cx, || false);
  let n_error = signal(cx, String::new);
  let n_name = signal(cx, String::new);
  let n_phone = signal(cx, String::new);
  let n_phone_label = signal(cx, String::new);
  let n_dob = signal(cx, String::new);
  let n_age = signal(cx, String::new);
  let n_address = signal(cx, String::new);
  let n_opening = signal(cx, String::new);
  let n_notes = signal(cx, String::new);

  Ok(view! {
    <div class="flex flex-col gap-3">
        <div class="flex flex-wrap items-center gap-2">
            <div class="relative min-w-48 flex-1">
                icon(
                    data: iconify_icon!("lucide:search"),
                    attrs: attributes! {
                        class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground"
                    }
                )
                input(
                    attrs: attributes! {
                        type="search"
                        class="pl-9"
                        placeholder=(t!(renters_search.placeholder))
                        aria-label=(t!(renters_search))
                        autocomplete="off"
                        :value=$(query.get())
                        @input=$(|e: Event| query.set(e.target.value))
                    }
                )
            </div>
            segments(label: &filter_label, options: &filters, value: &filter)
            if can_manage {
                button(
                    size: ButtonSize::Sm,
                    attrs: attributes! {
                        type="button"
                        class="gap-1.5"
                        @click=$(|_e: Event| {
                            n_name.set("".to_owned());
                            n_phone.set("".to_owned());
                            n_phone_label.set("".to_owned());
                            n_dob.set("".to_owned());
                            n_age.set("".to_owned());
                            n_address.set("".to_owned());
                            n_opening.set("".to_owned());
                            n_notes.set("".to_owned());
                            n_error.set("".to_owned());
                            n_open.set(true);
                        })
                    },
                    icon(
                        data: iconify_icon!("lucide:user-plus"),
                        attrs: attributes! { class="size-4" }
                    )
                    (t!(renters_new))
                )
            }
        </div>
        <div class="overflow-hidden rounded-xl border bg-card shadow-xs">
            if let Some(error) = &error {
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: &load_failed,
                    description: Some(error.as_str())
                )
            } else if total == 0 {
                empty(
                    icon_data: iconify_icon!("lucide:users"),
                    title: &no_renters,
                    description: Some(no_renters_hint.as_str())
                )
            } else if rows.is_empty() {
                empty(
                    icon_data: iconify_icon!("lucide:search-x"),
                    title: &no_match,
                    description: Some(no_match_hint.as_str())
                )
            } else {
                <ul class="flex flex-col divide-y">
                    #[key(row.renter.id)]
                    for row in &rows {
                        let id = row.renter.id;
                        let balance = ledgers
                            .get(&id)
                            .and_then(|l| balance_badge(cx, l.balance));
                        let phones = phones_summary(&row.phones);
                        let photo = row.photo.map(|p| format!("/api/rooms/files/{p}"));
                        let where_ = if !row.rooms.is_empty() {
                            tr!(cx, room_name, code: row.rooms.join(", "))
                        } else if let Some(left) = row.left_on {
                            tr!(cx, renters_left_on, date: date_label(cx, left))
                        } else if row.has_stays {
                            tr!(cx, renters_filter, filter: "past")
                        } else {
                            tr!(cx, renters_no_room)
                        };
                        <li>
                            <button
                                type="button"
                                class="flex w-full cursor-pointer items-center gap-3 px-3 py-2.5 text-left transition-colors outline-none hover:bg-muted/50 focus-visible:bg-muted/60 aria-pressed:bg-primary/5"
                                :aria-pressed=$(if renter_sel.get() == id {
                                    "true"
                                } else {
                                    "false"
                                })
                                @click=$(|_e: Event| {
                                    renter_sel.set(id);
                                    let _js = raw!(
                                        "(() => { window.history.replaceState(null, '', '/rooms?view=renters&renter=' + ${id}.toString()); if (window.innerWidth < 1024) document.getElementById('renter-panel')?.scrollIntoView({ behavior: 'smooth', block: 'start' }); })()",
                                        (),
                                    );
                                })
                            >
                                if let Some(src) = &photo {
                                    <img
                                        src=(src)
                                        alt=""
                                        loading="lazy"
                                        class="size-10 shrink-0 rounded-full border bg-muted object-cover"
                                    >
                                } else {
                                    <span
                                        class="inline-flex size-10 shrink-0 items-center justify-center rounded-full bg-primary/10 text-sm font-semibold text-primary"
                                    >
                                        (initials(&row.renter.name))
                                    </span>
                                }
                                <span class="flex min-w-0 flex-1 flex-col">
                                    <span class="truncate font-medium">
                                        (&row.renter.name)
                                    </span>
                                    <span class="truncate text-xs text-muted-foreground">
                                        (&where_)
                                        if let Some(phones) = &phones {
                                            " · "
                                            (phones)
                                        }
                                    </span>
                                </span>
                                if let Some((text, tone)) = &balance {
                                    <span
                                        class=(format!(
                                            "shrink-0 rounded-md border px-1.5 py-0.5 text-xs font-medium tabular-nums {tone}",
                                        ))
                                    >
                                        (text)
                                    </span>
                                }
                                if row.documents > 0 {
                                    <span
                                        class="inline-flex shrink-0 items-center gap-1 text-xs text-muted-foreground"
                                        title=(t!(audit_entity, entity: "document"))
                                    >
                                        icon(
                                            data: iconify_icon!("lucide:id-card"),
                                            attrs: attributes! { class="size-3.5" }
                                        )
                                        (row.documents)
                                    </span>
                                }
                                icon(
                                    data: iconify_icon!("lucide:chevron-right"),
                                    attrs: attributes! { class="size-4 shrink-0 text-muted-foreground" }
                                )
                            </button>
                        </li>
                    }
                </ul>
            }
        </div>
    </div>

    form_dialog(
        id: "new-renter-dialog",
        open: &n_open,
        saving: &n_saving,
        error: Some(&n_error),
        wide: true,
        title: view! { (t!(renters_new)) },
        description: view! { (t!(renters_new.text)) },
        submit_text: &add_text,
        glyph: Some(iconify_icon!("lucide:check")),
        // Not `submit!`: the procedure returns the new renter's id, to select them.
        submit: attributes! {
            @click=$(async |_e: Event| {
                n_saving.set(true);
                let result = create_renter_proc(
                    n_name.get(),
                    n_phone.get(),
                    n_phone_label.get(),
                    n_dob.get(),
                    n_age.get(),
                    n_address.get(),
                    n_opening.get(),
                    n_notes.get(),
                ).await;
                n_saving.set(false);
                if result.is_ok() {
                    n_open.set(false);
                    let new_id = result.unwrap();
                    renter_sel.set(new_id);
                    let _js = raw!(
                        "window.history.replaceState(null, '', '/rooms?view=renters&renter=' + ${new_id}.toString())",
                        (),
                    );
                    toast.set(
                        Toast {
                            seq: toast.get().seq + 1,
                            kind: "success".to_owned(),
                            title: added.clone(),
                            description: n_name.get().trim().to_owned(),
                        },
                    );
                    filter.set("all".to_owned());
                    version.increment();
                } else {
                    n_error.set(result.unwrap_err());
                }
            })
        },
        renter_fields(
            prefix: "new-renter",
            name: &n_name,
            phone: &n_phone,
            phone_label: &n_phone_label,
            dob: &n_dob,
            age: &n_age,
            address: &n_address,
            opening_balance: &n_opening,
            notes: &n_notes,
            examples: true
        )
    )
})
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::entities::renters;
  use crate::utils::db::now;
  use crate::views::rooms::widgets::tests::phones;

  #[test]
  fn search_finds_any_phone_or_label() {
    let row = rooms::RenterRow {
      renter: renters::Model {
        id: 1,
        name: "Ram Kumar".to_owned(),
        phone: Some("98765 43210".to_owned()),
        dob: None,
        age: None,
        age_on: None,
        address: Some("12 Station Road, Patna".to_owned()),
        notes: None,
        opening_balance: 0,
        created_by: "u".to_owned(),
        created_at: now(),
        updated_at: now(),
      },
      rooms: vec!["03".to_owned()],
      left_on: None,
      has_stays: true,
      phones: phones(&[
        ("98765 43210", None),
        ("+91 91234 56789", Some("Wife WhatsApp")),
      ]),
      photo: None,
      documents: 0,
    };
    for text in [
      "ram k",
      "9876543",
      "98 76",
      "91234 56",
      "wife",
      "wife what",
      "station road",
      "patna",
      "03",
    ] {
      assert!(found(&row, text), "{text}");
    }
    for text in ["shyam", "55555", "3210+91", "room 03"] {
      assert!(!found(&row, text), "{text}");
    }
  }
}

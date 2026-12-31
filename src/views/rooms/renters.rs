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
use crate::features::records::{date_label, default_month, today};
use crate::features::rooms::{self, RenterInput};
use crate::state::AppState;
use crate::views::rooms::widgets::{balance_badge, renter_fields};

#[procedure]
async fn create_renter_proc(
  cx: &Cx,
  name: String,
  phone: String,
  dob: String,
  age: String,
  opening_balance: String,
  notes: String,
) -> Result<std::result::Result<i32, String>> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let input = RenterInput {
    name,
    phone,
    dob,
    age,
    notes,
    opening_balance,
  };
  Ok(
    rooms::create_renter(db, Actor::from_viewer(viewer), &input)
      .await
      .map(|(id, _)| id),
  )
}

const FILTERS: [(&str, &str); 3] = [
  ("current", "Living here"),
  ("past", "Moved out"),
  ("all", "All"),
];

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
  let error = loaded.as_ref().err().cloned();
  let all = loaded.unwrap_or_default();
  let total = all.len();
  let rows: Vec<rooms::RenterRow> = all
    .into_iter()
    .filter(|r| match wanted.as_str() {
      "current" => !r.rooms.is_empty(),
      "past" => r.rooms.is_empty(),
      _ => true,
    })
    .filter(|r| {
      text.is_empty()
        || r.renter.name.to_lowercase().contains(&text)
        || r
          .renter
          .phone
          .as_deref()
          .is_some_and(|p| p.replace(' ', "").contains(&text.replace(' ', "")))
        || r.rooms.iter().any(|c| c == &text)
    })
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
  let n_dob = signal(cx, String::new);
  let n_age = signal(cx, String::new);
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
                        placeholder="Name, phone or room"
                        aria-label="Search renters"
                        autocomplete="off"
                        :value=$(query.get())
                        @input=$(|e: Event| query.set(e.target.value))
                    }
                )
            </div>
            segments(label: "Show", options: &FILTERS, value: &filter)
            if can_manage {
                button(
                    size: ButtonSize::Sm,
                    attrs: attributes! {
                        type="button"
                        class="gap-1.5"
                        @click=$(|_e: Event| {
                            n_name.set("".to_owned());
                            n_phone.set("".to_owned());
                            n_dob.set("".to_owned());
                            n_age.set("".to_owned());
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
                    "New renter"
                )
            }
        </div>
        <div class="overflow-hidden rounded-xl border bg-card shadow-xs">
            if let Some(error) = &error {
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: "Couldn't load renters",
                    description: Some(error.as_str())
                )
            } else if total == 0 {
                empty(
                    icon_data: iconify_icon!("lucide:users"),
                    title: "No renters yet",
                    description: Some(
                        "Add someone to a room from the Plan, or add a renter here.",
                    )
                )
            } else if rows.is_empty() {
                empty(
                    icon_data: iconify_icon!("lucide:search-x"),
                    title: "No one matches",
                    description: Some("Try another name, or show everyone.")
                )
            } else {
                <ul class="flex flex-col divide-y">
                    #[key(row.renter.id)]
                    for row in &rows {
                        let id = row.renter.id;
                        let balance = ledgers
                            .get(&id)
                            .and_then(|l| balance_badge(l.balance));
                        let photo = row.photo.map(|p| format!("/api/rooms/files/{p}"));
                        let where_ = if !row.rooms.is_empty() {
                            format!("Room {}", row.rooms.join(", "))
                        } else if let Some(left) = row.left_on {
                            format!("Moved out {}", date_label(left))
                        } else if row.has_stays {
                            "Moved out".to_owned()
                        } else {
                            "No room yet".to_owned()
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
                                        if let Some(phone) = &row.renter.phone {
                                            " · "
                                            (phone)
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
                                        title="Documents"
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
        title: view! { "New renter" },
        description: view! {
            "Only the name is needed. Photo, documents and a room can be added after."
        },
        submit_text: "Add renter",
        glyph: Some(iconify_icon!("lucide:check")),
        // Not `submit!`: the procedure returns the new renter's id, to select them.
        submit: attributes! {
            @click=$(async |_e: Event| {
                n_saving.set(true);
                let result = create_renter_proc(
                    n_name.get(),
                    n_phone.get(),
                    n_dob.get(),
                    n_age.get(),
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
                            title: "Renter added".to_owned(),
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
            dob: &n_dob,
            age: &n_age,
            opening_balance: &n_opening,
            notes: &n_notes,
            examples: true
        )
    )
})
}

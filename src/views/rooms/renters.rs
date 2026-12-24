//! The Renters list: search, current / past / all, and (admins and adders)
//! "New renter" for someone not in a room yet. Picking a renter opens them in
//! the renter panel.

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, procedure, shard, signal},
  view::{View, attributes, view},
};

use crate::components::button::{ButtonSize, ButtonVariant, button};
use crate::components::dialog::{
  dialog, dialog_content, dialog_description, dialog_footer, dialog_header, dialog_title,
};
use crate::components::empty::empty;
use crate::components::input::input;
use crate::components::toast::Toast;
use crate::features::auth::{require_access, require_adder};
use crate::features::rooms::{self, RenterInput, date_label};
use crate::state::AppState;
use crate::views::rooms::widgets::{
  SEGMENT, busy_icon, form_error, initials, notes_field, text_field,
};

#[procedure]
async fn create_renter_proc(
  cx: &Cx,
  name: String,
  phone: String,
  dob: String,
  age: String,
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
  };
  Ok(
    rooms::create_renter(db, &viewer.user.id, &input)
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

  // New renter.
  let n_open = signal(cx, || false);
  let n_saving = signal(cx, || false);
  let n_error = signal(cx, String::new);
  let n_name = signal(cx, String::new);
  let n_phone = signal(cx, String::new);
  let n_dob = signal(cx, String::new);
  let n_age = signal(cx, String::new);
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
            <div
                class="inline-flex items-center gap-1 rounded-lg border bg-muted/60 p-1"
                role="group"
                aria-label="Show"
            >
                for (value, label) in FILTERS {
                    let v = value.to_owned();
                    <button
                        type="button"
                        class=(SEGMENT)
                        :aria-pressed=$(if filter.get() == value {
                            "true"
                        } else {
                            "false"
                        })
                        @click=$(|_e: Event| filter.set(v.clone()))
                    >
                        (label)
                    </button>
                }
            </div>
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
                                        "(() => { if (window.innerWidth < 1024) document.getElementById('renter-panel')?.scrollIntoView({ behavior: 'smooth', block: 'start' }); })()",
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

    dialog(
        open: $(n_open.get()),
        attrs: attributes! {
            id="new-renter-dialog"
            aria-labelledby="new-renter-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !n_saving.get() {
                    n_open.set(false);
                }
            })
            @click=$(|e: Event| if e.target.id == "new-renter-dialog" {
                if !n_saving.get() {
                    n_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-lg" },
            dialog_header(
                dialog_title(attrs: attributes! { id="new-renter-title" }, "New renter")
                dialog_description(
                    "Only the name is needed. Photo, documents and a room can be added after."
                )
            )
            <div class="flex flex-col gap-4">
                <div class="grid gap-3 sm:grid-cols-2">
                    text_field(
                        id: "new-renter-name",
                        title: "Name",
                        value: &n_name,
                        required: true,
                        placeholder: Some("Full name")
                    )
                    text_field(
                        id: "new-renter-phone",
                        title: "Phone",
                        value: &n_phone,
                        kind: Some("tel"),
                        placeholder: Some("98765 43210")
                    )
                    text_field(
                        id: "new-renter-dob",
                        title: "Date of birth",
                        value: &n_dob,
                        kind: Some("date")
                    )
                    text_field(
                        id: "new-renter-age",
                        title: "Age",
                        value: &n_age,
                        kind: Some("number"),
                        hint: Some("If the date of birth isn't known")
                    )
                </div>
                notes_field(id: "new-renter-notes", value: &n_notes)
            </div>
            form_error(error: &n_error)
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(n_saving.get())
                        @click=$(|_e: Event| n_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(n_saving.get())
                        @click=$(async |_e: Event| {
                            n_saving.set(true);
                            let result = create_renter_proc(
                                n_name.get(),
                                n_phone.get(),
                                n_dob.get(),
                                n_age.get(),
                                n_notes.get(),
                            ).await;
                            n_saving.set(false);
                            if result.is_ok() {
                                n_open.set(false);
                                renter_sel.set(result.unwrap());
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
                    busy_icon(busy: &n_saving, glyph: iconify_icon!("lucide:check"))
                    "Add renter"
                )
            )
        )
    )
})
}

//! The selected renter (`renter_sel`): profile and photo, identity documents
//! with their files, stays and recent activity. Admins and adders can edit the
//! profile, set the photo, add documents and files (cropped and compressed in
//! the browser by `assets/cropper.js`), and delete files, documents or the
//! renter.

use std::collections::HashMap;

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, procedure, shard, signal},
  view::{View, ViewExt, attributes, element_id, view},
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
use crate::entities::renter_documents::DocumentType;
use crate::features::auth::{require_access, require_adder, user_names};
use crate::features::records::{inr, today};
use crate::features::rooms::{
  self, ActivityScope, DocumentInput, RenterInput, current_age, date_label, document_title,
  period_label,
};
use crate::state::AppState;
use crate::views::rooms::activity::activity_list;
use crate::views::rooms::widgets::{
  SELECT, busy_icon, date_value, form_error, initials, notes_field, num_value, text_field,
  upload_button,
};

type Answer = std::result::Result<String, String>;

#[procedure]
async fn update_renter_proc(
  cx: &Cx,
  id: i32,
  name: String,
  phone: String,
  dob: String,
  age: String,
  notes: String,
) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let input = RenterInput {
    name,
    phone,
    dob,
    age,
    notes,
  };
  Ok(rooms::update_renter(db, &viewer.user.id, id, &input).await)
}

#[procedure]
async fn delete_renter_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let state = context::<AppState>(cx);
  Ok(
    match rooms::delete_renter(&state.db, &viewer.user.id, id).await {
      Ok((summary, keys)) => {
        if let Some(storage) = &state.config.storage {
          storage.delete_all(&state.http, &keys).await;
        }
        Ok(summary)
      }
      Err(e) => Err(e),
    },
  )
}

#[procedure]
async fn add_document_proc(
  cx: &Cx,
  renter_id: i32,
  doc_type: String,
  label: String,
  number: String,
) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let input = DocumentInput {
    doc_type,
    label,
    number,
  };
  Ok(
    rooms::add_document(db, &viewer.user.id, renter_id, &input)
      .await
      .map(|(_, summary)| format!("{summary}. Now add its photos or PDF.")),
  )
}

#[procedure]
async fn delete_document_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let state = context::<AppState>(cx);
  Ok(
    match rooms::delete_document(&state.db, &viewer.user.id, id).await {
      Ok((summary, keys)) => {
        if let Some(storage) = &state.config.storage {
          storage.delete_all(&state.http, &keys).await;
        }
        Ok(summary)
      }
      Err(e) => Err(e),
    },
  )
}

#[procedure]
async fn delete_file_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let state = context::<AppState>(cx);
  Ok(
    match rooms::delete_file(&state.db, &viewer.user.id, id).await {
      Ok((summary, key)) => {
        if let Some(storage) = &state.config.storage {
          storage.delete_all(&state.http, &[key]).await;
        }
        Ok(summary)
      }
      Err(e) => Err(e),
    },
  )
}

fn name_of(names: &HashMap<String, String>, user_id: &str) -> String {
  names
    .get(user_id)
    .cloned()
    .unwrap_or_else(|| "someone".to_owned())
}

fn file_url(id: i32) -> String {
  format!("/api/rooms/files/{id}")
}

/// `1.2 MB`, `340 KB`.
fn size_label(bytes: i32) -> String {
  let bytes = f64::from(bytes.max(0));
  if bytes >= 1024.0 * 1024.0 {
    format!("{:.1} MB", bytes / 1024.0 / 1024.0)
  } else {
    format!("{} KB", (bytes / 1024.0).ceil())
  }
}

#[shard]
pub async fn renter_panel(
  cx: &Cx,
  version: Signal<usize>,
  renter_sel: Signal<i32>,
  room_sel: Signal<String>,
  mode: Signal<String>,
  toast: Signal<Toast>,
) -> Result<impl View> {
  let viewer = require_access(cx).await?;
  let can_manage = viewer.access.can_add();
  let _ = version.get();
  let id = renter_sel.get().max(0);
  let state = context::<AppState>(cx);
  let db = &state.db;
  let storage_ready = state.config.storage.is_some();
  let loaded = if id == 0 {
    Ok(None)
  } else {
    rooms::renter_detail(db, id).await
  };
  let (error, detail) = match loaded {
    Ok(d) => (None, d),
    Err(e) => (Some(e), None),
  };
  let log = if detail.is_some() {
    rooms::activity(db, ActivityScope::Renter(id), 10)
      .await
      .unwrap_or_default()
  } else {
    Vec::new()
  };
  let mut user_ids: Vec<&str> = log.iter().map(|a| a.user_id.as_str()).collect();
  if let Some(d) = &detail {
    user_ids.push(d.renter.created_by.as_str());
    user_ids.extend(d.documents.iter().map(|doc| doc.doc.created_by.as_str()));
  }
  user_ids.sort_unstable();
  user_ids.dedup();
  let names: HashMap<String, String> = user_names(cx, &user_ids).await;

  // Edit profile.
  let e_open = signal(cx, || false);
  let e_saving = signal(cx, || false);
  let e_error = signal(cx, String::new);
  let e_name = signal(cx, String::new);
  let e_phone = signal(cx, String::new);
  let e_dob = signal(cx, String::new);
  let e_age = signal(cx, String::new);
  let e_notes = signal(cx, String::new);
  // Delete renter.
  let x_open = signal(cx, || false);
  let x_saving = signal(cx, || false);
  // Add document.
  let doc_open = signal(cx, || false);
  let doc_saving = signal(cx, || false);
  let doc_error = signal(cx, String::new);
  let doc_type = signal(cx, || "aadhaar".to_owned());
  let doc_label = signal(cx, String::new);
  let doc_number = signal(cx, String::new);
  // Delete document / file.
  let dd_open = signal(cx, || false);
  let dd_saving = signal(cx, || false);
  let dd_id = signal(cx, || 0i32);
  let dd_title = signal(cx, String::new);
  let df_open = signal(cx, || false);
  let df_saving = signal(cx, || false);
  let df_id = signal(cx, || 0i32);
  let df_title = signal(cx, String::new);

  let Some(detail) = detail else {
    return Ok(
      view! {
        <div class="rounded-xl border bg-card shadow-xs">
            if let Some(error) = &error {
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: "Couldn't load the renter",
                    description: Some(error.as_str())
                )
            } else if id == 0 {
                empty(
                    icon_data: iconify_icon!("lucide:id-card"),
                    title: "Pick a renter",
                    description: Some(
                        "Their details, documents and where they have lived show here.",
                    )
                )
            } else {
                empty(
                    icon_data: iconify_icon!("lucide:search-x"),
                    title: "Renter not found",
                    description: Some("They may have been deleted.")
                )
            }
        </div>
    }
      .boxed(),
    );
  };

  let renter = detail.renter.clone();
  let age = current_age(&renter, today());
  let mut facts: Vec<(&str, String)> = Vec::new();
  if let Some(dob) = renter.dob {
    facts.push(("Born", date_label(dob)));
  }
  if let Some(age) = age {
    facts.push((
      "Age",
      if renter.dob.is_some() {
        format!("{age}")
      } else {
        format!("about {age}")
      },
    ));
  }
  let current_rooms: Vec<String> = detail
    .stays
    .iter()
    .filter(|s| s.end_date.is_none())
    .map(|s| s.room_code.clone())
    .collect();
  let subtitle = if current_rooms.is_empty() {
    "Not living here now".to_owned()
  } else {
    format!("Room {}", current_rooms.join(", "))
  };
  let added = format!(
    "Added by {} on {}",
    name_of(&names, &renter.created_by),
    date_label(renter.created_at.date_naive())
  );
  let photo_src = detail.photo.as_ref().map(|p| file_url(p.id));
  let photo_id = detail.photo.as_ref().map(|p| p.id).unwrap_or(0);
  let upload_photo = format!("/api/rooms/upload?renter={id}");
  let photo_title = format!("Photo of {}", renter.name);
  let tel = renter.phone.as_ref().map(|p| {
    format!(
      "tel:{}",
      p.chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect::<String>()
    )
  });
  let name_v = renter.name.clone();
  let phone_v = renter.phone.clone().unwrap_or_default();
  let dob_v = date_value(renter.dob);
  let age_v = if renter.dob.is_some() {
    String::new()
  } else {
    num_value(age)
  };
  let notes_v = renter.notes.clone().unwrap_or_default();
  let delete_name = renter.name.clone();
  let menu = element_id(cx);
  let doc_types: Vec<(String, &str)> = DocumentType::ALL
    .iter()
    .map(|t| (t.slug().to_owned(), t.label()))
    .collect();

  Ok(view! {
    <div class="flex flex-col gap-5 rounded-xl border bg-card p-4 shadow-xs">
        // ---- Profile ----
        <div class="flex items-start gap-3">
            if let Some(src) = &photo_src {
                <a
                    href=(src)
                    target="_blank"
                    rel="noopener"
                    class="shrink-0"
                    title="Open photo"
                >
                    <img
                        src=(src)
                        alt=(format!("Photo of {}", renter.name))
                        class="size-16 rounded-xl border bg-muted object-cover"
                    >
                </a>
            } else {
                <span
                    class="inline-flex size-16 shrink-0 items-center justify-center rounded-xl bg-primary/10 text-xl font-semibold text-primary"
                >
                    (initials(&renter.name))
                </span>
            }
            <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                <h2 class="truncate text-xl font-semibold tracking-tight">
                    (&renter.name)
                </h2>
                <span class="text-sm text-muted-foreground">(&subtitle)</span>
                if let (Some(phone), Some(tel)) = (&renter.phone, &tel) {
                    <a
                        href=(tel)
                        class="inline-flex w-fit items-center gap-1.5 text-sm font-medium text-primary underline-offset-4 hover:underline"
                    >
                        icon(
                            data: iconify_icon!("lucide:phone"),
                            attrs: attributes! { class="size-3.5" }
                        )
                        (phone)
                    </a>
                }
            </div>
            if can_manage {
                dropdown_menu(
                    dropdown_menu_trigger(
                        target: &menu,
                        attrs: attributes! {
                            aria-label="Renter actions"
                            class=(topcoat::view::class!(
                                button_variants(ButtonVariant::Ghost, ButtonSize::Icon),
                                "[&]:size-8 shrink-0",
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
                                    e_name.set(name_v.clone());
                                    e_phone.set(phone_v.clone());
                                    e_dob.set(dob_v.clone());
                                    e_age.set(age_v.clone());
                                    e_notes.set(notes_v.clone());
                                    e_error.set("".to_owned());
                                    e_open.set(true);
                                })
                            },
                            icon(data: iconify_icon!("lucide:pencil"))
                            "Edit details"
                        )
                        if photo_id > 0 {
                            dropdown_menu_item(
                                close: Some(&menu),
                                attrs: attributes! {
                                    @click=$(|_e: Event| {
                                        df_id.set(photo_id);
                                        df_title.set("their photo".to_owned());
                                        df_open.set(true);
                                    })
                                },
                                icon(data: iconify_icon!("lucide:image-off"))
                                "Remove photo"
                            )
                        }
                        dropdown_menu_separator()
                        dropdown_menu_item(
                            close: Some(&menu),
                            attrs: attributes! {
                                class="text-destructive hover:bg-destructive/10"
                                @click=$(|_e: Event| x_open.set(true))
                            },
                            icon(data: iconify_icon!("lucide:trash-2"))
                            "Delete renter"
                        )
                    )
                )
            }
        </div>
        if !facts.is_empty() {
            <dl class="grid grid-cols-2 gap-3">
                for (title, value) in &facts {
                    <div class="flex flex-col">
                        <dt class="text-xs text-muted-foreground">(*title)</dt>
                        <dd class="text-sm font-medium tabular-nums">(value)</dd>
                    </div>
                }
            </dl>
        }
        if let Some(notes) = &renter.notes {
            <p
                class="rounded-lg bg-muted/50 px-3 py-2 text-sm whitespace-pre-line text-muted-foreground"
            >
                (notes)
            </p>
        }
        if can_manage {
            <div class="flex flex-wrap gap-2">
                if storage_ready {
                    upload_button(
                        url: &upload_photo,
                        mode: "photo",
                        title: &photo_title,
                        text: if photo_id > 0 { "Change photo" } else { "Add photo" },
                        small: true
                    )
                }
                button(
                    variant: ButtonVariant::Outline,
                    size: ButtonSize::Sm,
                    attrs: attributes! {
                        type="button"
                        class="gap-1.5"
                        @click=$(|_e: Event| {
                            doc_type.set("aadhaar".to_owned());
                            doc_label.set("".to_owned());
                            doc_number.set("".to_owned());
                            doc_error.set("".to_owned());
                            doc_open.set(true);
                        })
                    },
                    icon(
                        data: iconify_icon!("lucide:id-card"),
                        attrs: attributes! { class="size-4" }
                    )
                    "Add document"
                )
            </div>
            if !storage_ready {
                <p class="text-xs text-muted-foreground">
                    "File storage isn't set up on this server, so photos and files can't be uploaded."
                </p>
            }
        }
        <p class="text-xs text-muted-foreground">(&added)</p>

        // ---- Documents ----
        <section class="flex flex-col gap-2">
            <h3 class="text-sm font-semibold">"Documents"</h3>
            if detail.documents.is_empty() {
                <p
                    class="rounded-lg border border-dashed px-3 py-4 text-center text-sm text-muted-foreground"
                >
                    "No documents yet."
                </p>
            } else {
                <ul class="flex flex-col gap-3">
                    #[key(doc.doc.id)]
                    for doc in &detail.documents {
                        let title = document_title(
                            doc.doc.doc_type,
                            doc.doc.label.as_deref(),
                        );
                        let doc_id = doc.doc.id;
                        let delete_title = title.clone();
                        let upload_url = format!(
                            "/api/rooms/upload?renter={id}&document={doc_id}",
                        );
                        let upload_title = format!("{title} of {}", renter.name);
                        let by = format!(
                            "Added by {} on {}",
                            name_of(&names, &doc.doc.created_by),
                            date_label(doc.doc.created_at.date_naive()),
                        );
                        let full = doc.files.len() as u64 >= rooms::FILES_PER_DOCUMENT;
                        <li
                            class="flex flex-col gap-2 rounded-lg border bg-background/60 p-3"
                        >
                            <div class="flex items-start gap-2">
                                <span
                                    class="mt-0.5 inline-flex size-7 shrink-0 items-center justify-center rounded-md bg-primary/10 text-primary"
                                >
                                    icon(
                                        data: iconify_icon!("lucide:id-card"),
                                        attrs: attributes! { class="size-4" }
                                    )
                                </span>
                                <div class="flex min-w-0 flex-1 flex-col">
                                    <span class="text-sm font-medium">(&title)</span>
                                    if let Some(number) = &doc.doc.number {
                                        <span class="font-mono text-xs tracking-wide">
                                            (number)
                                        </span>
                                    }
                                    <span class="text-xs text-muted-foreground">(&by)</span>
                                </div>
                                if can_manage {
                                    button(
                                        variant: ButtonVariant::Ghost,
                                        size: ButtonSize::Icon,
                                        attrs: attributes! {
                                            type="button"
                                            aria-label="Delete document"
                                            title="Delete document"
                                            class="[&]:size-8 text-muted-foreground hover:text-destructive"
                                            @click=$(|_e: Event| {
                                                dd_id.set(doc_id);
                                                dd_title.set(delete_title.clone());
                                                dd_open.set(true);
                                            })
                                        },
                                        icon(
                                            data: iconify_icon!("lucide:trash-2"),
                                            attrs: attributes! { class="size-4" }
                                        )
                                    )
                                }
                            </div>
                            if !doc.files.is_empty() {
                                <div class="grid grid-cols-3 gap-2">
                                    #[key(f.id)]
                                    for f in &doc.files {
                                        let url = file_url(f.id);
                                        let fid = f.id;
                                        let file_title = format!("a file of {title}");
                                        let is_pdf = f.content_type == "application/pdf";
                                        let size = size_label(f.size_bytes);
                                        <div class="group relative">
                                            <a
                                                href=(&url)
                                                target="_blank"
                                                rel="noopener"
                                                class="block overflow-hidden rounded-md border bg-muted"
                                                title=(format!("Open ({size})"))
                                            >
                                                if is_pdf {
                                                    <span
                                                        class="flex aspect-[4/3] flex-col items-center justify-center gap-1 text-muted-foreground"
                                                    >
                                                        icon(
                                                            data: iconify_icon!("lucide:file-text"),
                                                            attrs: attributes! { class="size-6" }
                                                        )
                                                        <span class="text-[10px]">
                                                            "PDF · "
                                                            (&size)
                                                        </span>
                                                    </span>
                                                } else {
                                                    <img
                                                        src=(&url)
                                                        alt=(&title)
                                                        loading="lazy"
                                                        class="aspect-[4/3] w-full object-cover"
                                                    >
                                                }
                                            </a>
                                            if can_manage {
                                                <button
                                                    type="button"
                                                    aria-label="Remove file"
                                                    title="Remove file"
                                                    class="absolute top-1 right-1 inline-flex size-6 cursor-pointer items-center justify-center rounded-full bg-background/90 text-muted-foreground shadow-sm hover:text-destructive"
                                                    @click=$(|_e: Event| {
                                                        df_id.set(fid);
                                                        df_title.set(file_title.clone());
                                                        df_open.set(true);
                                                    })
                                                >
                                                    icon(
                                                        data: iconify_icon!("lucide:x"),
                                                        attrs: attributes! { class="size-3.5" }
                                                    )
                                                </button>
                                            }
                                        </div>
                                    }
                                </div>
                            }
                            if can_manage {
                                if storage_ready {
                                    if !full {
                                        <div>
                                            upload_button(
                                                url: &upload_url,
                                                mode: "doc",
                                                title: &upload_title,
                                                text: if doc.files.is_empty() {
                                                    "Add photo or PDF"
                                                } else {
                                                    "Add another page"
                                                },
                                                small: true
                                            )
                                        </div>
                                    }
                                }
                            }
                        </li>
                    }
                </ul>
            }
        </section>

        // ---- Stays ----
        <section class="flex flex-col gap-2">
            <h3 class="text-sm font-semibold">"Stays"</h3>
            if detail.stays.is_empty() {
                <p
                    class="rounded-lg border border-dashed px-3 py-4 text-center text-sm text-muted-foreground"
                >
                    "Not assigned to a room yet. Pick a vacant room on the Plan and add them there."
                </p>
            } else {
                <ul class="flex flex-col divide-y rounded-lg border">
                    #[key(stay.id)]
                    for stay in &detail.stays {
                        let code = stay.room_code.clone();
                        let period = period_label(stay.start_date, stay.end_date);
                        let rent = stay.monthly_rent.map(
                            |r| format!("{}/mo", inr(r.into())),
                        );
                        let open = stay.end_date.is_none();
                        <li class="flex items-center gap-3 px-3 py-2">
                            <button
                                type="button"
                                class=(if open {
                                    "inline-flex min-w-11 cursor-pointer justify-center rounded-md border border-primary/40 bg-primary/10 px-2 py-1 text-sm font-semibold text-primary tabular-nums hover:bg-primary/20"
                                } else {
                                    "inline-flex min-w-11 cursor-pointer justify-center rounded-md border px-2 py-1 text-sm font-semibold tabular-nums hover:bg-muted"
                                })
                                title="Open room"
                                @click=$(|_e: Event| {
                                    room_sel.set(code.clone());
                                    mode.set("plan".to_owned());
                                })
                            >
                                (&stay.room_code)
                            </button>
                            <div class="flex min-w-0 flex-col">
                                <span class="text-sm tabular-nums">(&period)</span>
                                if let Some(rent) = &rent {
                                    <span class="text-xs text-muted-foreground tabular-nums">
                                        (rent)
                                    </span>
                                }
                            </div>
                        </li>
                    }
                </ul>
            }
        </section>

        <section class="flex flex-col gap-2">
            <h3 class="text-sm font-semibold">"Recent changes"</h3>
            activity_list(entries: &log, names: &names, compact: true)
        </section>
    </div>

    // ---------------- Edit details ----------------
    dialog(
        open: $(e_open.get()),
        attrs: attributes! {
            id="renter-edit-dialog"
            aria-labelledby="renter-edit-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !e_saving.get() {
                    e_open.set(false);
                }
            })
            @click=$(|e: Event| if e.target.id == "renter-edit-dialog" {
                if !e_saving.get() {
                    e_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-lg" },
            dialog_header(
                dialog_title(
                    attrs: attributes! { id="renter-edit-title" },
                    "Edit details"
                )
                dialog_description(
                    "Only the name is needed. With a date of birth the age is worked out from it."
                )
            )
            <div class="flex flex-col gap-4">
                <div class="grid gap-3 sm:grid-cols-2">
                    text_field(
                        id: "renter-edit-name",
                        title: "Name",
                        value: &e_name,
                        required: true
                    )
                    text_field(
                        id: "renter-edit-phone",
                        title: "Phone",
                        value: &e_phone,
                        kind: Some("tel")
                    )
                    text_field(
                        id: "renter-edit-dob",
                        title: "Date of birth",
                        value: &e_dob,
                        kind: Some("date")
                    )
                    text_field(
                        id: "renter-edit-age",
                        title: "Age",
                        value: &e_age,
                        kind: Some("number"),
                        hint: Some("If the date of birth isn't known")
                    )
                </div>
                notes_field(id: "renter-edit-notes", value: &e_notes)
            </div>
            form_error(error: &e_error)
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(e_saving.get())
                        @click=$(|_e: Event| e_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(e_saving.get())
                        @click=$(async |_e: Event| {
                            e_saving.set(true);
                            let result = update_renter_proc(
                                id,
                                e_name.get(),
                                e_phone.get(),
                                e_dob.get(),
                                e_age.get(),
                                e_notes.get(),
                            ).await;
                            e_saving.set(false);
                            if result.is_ok() {
                                e_open.set(false);
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Renter updated".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                version.increment();
                            } else {
                                e_error.set(result.unwrap_err());
                            }
                        })
                    },
                    busy_icon(busy: &e_saving, glyph: iconify_icon!("lucide:check"))
                    "Save"
                )
            )
        )
    )

    // ---------------- Add document ----------------
    dialog(
        open: $(doc_open.get()),
        attrs: attributes! {
            id="document-dialog"
            aria-labelledby="document-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !doc_saving.get() {
                    doc_open.set(false);
                }
            })
            @click=$(|e: Event| if e.target.id == "document-dialog" {
                if !doc_saving.get() {
                    doc_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-md" },
            dialog_header(
                dialog_title(
                    attrs: attributes! { id="document-title" },
                    "Add a document"
                )
                dialog_description(
                    "Add it first, then upload its photos (front and back) or a PDF."
                )
            )
            <div class="flex flex-col gap-4">
                <div class="flex flex-col gap-1.5">
                    label(attrs: attributes! { for="document-type" }, "Type")
                    <select
                        id="document-type"
                        class=(SELECT)
                        :value=$(doc_type.get())
                        @change=$(|e: Event| doc_type.set(e.target.value))
                    >
                        for (value, text) in &doc_types {
                            <option value=(value)>(*text)</option>
                        }
                    </select>
                </div>
                <div :hidden=$(doc_type.get() != "other")>
                    text_field(
                        id: "document-label",
                        title: "Name of the document",
                        value: &doc_label,
                        required: true,
                        placeholder: Some("e.g. Driving licence")
                    )
                </div>
                text_field(
                    id: "document-number",
                    title: "Number",
                    value: &doc_number,
                    placeholder: Some("As printed on it")
                )
            </div>
            form_error(error: &doc_error)
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(doc_saving.get())
                        @click=$(|_e: Event| doc_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(doc_saving.get())
                        @click=$(async |_e: Event| {
                            doc_saving.set(true);
                            let result = add_document_proc(
                                id,
                                doc_type.get(),
                                if doc_type.get() == "other" {
                                    doc_label.get()
                                } else {
                                    "".to_owned()
                                },
                                doc_number.get(),
                            ).await;
                            doc_saving.set(false);
                            if result.is_ok() {
                                doc_open.set(false);
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Document added".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                version.increment();
                            } else {
                                doc_error.set(result.unwrap_err());
                            }
                        })
                    },
                    busy_icon(busy: &doc_saving, glyph: iconify_icon!("lucide:check"))
                    "Add"
                )
            )
        )
    )

    // ---------------- Delete document ----------------
    alert_dialog(
        open: $(dd_open.get()),
        attrs: attributes! {
            id="document-delete-dialog"
            aria-labelledby="document-delete-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !dd_saving.get() {
                    dd_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-md" },
            dialog_header(
                dialog_title(
                    attrs: attributes! { id="document-delete-title" },
                    "Delete this document?"
                )
                dialog_description(
                    <span class="font-medium text-foreground">$(dd_title.get())</span>
                    " and all its files are deleted for good."
                )
            )
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(dd_saving.get())
                        @click=$(|_e: Event| dd_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    variant: ButtonVariant::Destructive,
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(dd_saving.get())
                        @click=$(async |_e: Event| {
                            dd_saving.set(true);
                            let result = delete_document_proc(dd_id.get()).await;
                            dd_saving.set(false);
                            dd_open.set(false);
                            if result.is_ok() {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Document deleted".to_owned(),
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
                    busy_icon(busy: &dd_saving, glyph: iconify_icon!("lucide:trash-2"))
                    "Delete"
                )
            )
        )
    )

    // ---------------- Delete file / photo ----------------
    alert_dialog(
        open: $(df_open.get()),
        attrs: attributes! {
            id="file-delete-dialog"
            aria-labelledby="file-delete-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !df_saving.get() {
                    df_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-md" },
            dialog_header(
                dialog_title(
                    attrs: attributes! { id="file-delete-title" },
                    "Remove this file?"
                )
                dialog_description(
                    "Remove "
                    <span class="font-medium text-foreground">$(df_title.get())</span>
                    ". It is deleted for good."
                )
            )
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(df_saving.get())
                        @click=$(|_e: Event| df_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    variant: ButtonVariant::Destructive,
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(df_saving.get())
                        @click=$(async |_e: Event| {
                            df_saving.set(true);
                            let result = delete_file_proc(df_id.get()).await;
                            df_saving.set(false);
                            df_open.set(false);
                            if result.is_ok() {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "File removed".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                version.increment();
                            } else {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "error".to_owned(),
                                        title: "Could not remove".to_owned(),
                                        description: result.unwrap_err(),
                                    },
                                );
                            }
                        })
                    },
                    busy_icon(busy: &df_saving, glyph: iconify_icon!("lucide:trash-2"))
                    "Remove"
                )
            )
        )
    )

    // ---------------- Delete renter ----------------
    alert_dialog(
        open: $(x_open.get()),
        attrs: attributes! {
            id="renter-delete-dialog"
            aria-labelledby="renter-delete-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !x_saving.get() {
                    x_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-md" },
            dialog_header(
                dialog_title(
                    attrs: attributes! { id="renter-delete-title" },
                    "Delete "
                    (&delete_name)
                    "?"
                )
                dialog_description(
                    "Their stays, documents and files are deleted for good. To record that they left, use Move out on their room instead."
                )
            )
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(x_saving.get())
                        @click=$(|_e: Event| x_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    variant: ButtonVariant::Destructive,
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(x_saving.get())
                        @click=$(async |_e: Event| {
                            x_saving.set(true);
                            let result = delete_renter_proc(id).await;
                            x_saving.set(false);
                            x_open.set(false);
                            if result.is_ok() {
                                renter_sel.set(0i32);
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Renter deleted".to_owned(),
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
                    busy_icon(busy: &x_saving, glyph: iconify_icon!("lucide:trash-2"))
                    "Delete"
                )
            )
        )
    )
}
.boxed())
}

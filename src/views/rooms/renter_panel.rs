//! The selected renter (`renter_sel`): profile and photo, phone numbers, identity
//! documents with their files, what they owe, overrides and adjustments, stays and recent
//! activity. Admins and adders can edit the profile, manage the phone numbers (one is
//! the primary), set the photo, add documents and files (cropped and compressed in the browser by `assets/cropper.js`), add
//! overrides and adjustments, and delete those, files or documents. Only admins can
//! delete the renter, once nothing is linked to them.

use std::collections::HashMap;

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, procedure, shard, signal},
  view::{View, ViewExt, attributes, element_id, view},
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
use crate::components::toast::Toast;
use crate::entities::renter_adjustments::AdjustmentKind;
use crate::entities::renter_documents::DocumentType;
use crate::entities::tenancy_rent_changes;
use crate::features::audit::Actor;
use crate::features::auth::{require_access, require_adder, require_admin, user_names};
use crate::features::billing::{MonthLedger, MonthStatus, RenterLedger, effective_stay_rent};
use crate::features::records::{date_label, default_month, inr, month_label, today};
use crate::features::rooms::{
  self, ActivityScope, DocumentInput, PHONES_PER_RENTER, PhoneInput, RenterInput, current_age,
  document_title, period_label, phone_text, signed_inr,
};
use crate::state::AppState;
use crate::views::rooms::activity::activity_list;
use crate::views::rooms::widgets::{
  Answer, billing_label, date_value, money_field, month_short, num_value, phone_fields,
  phone_label_tag, primary_star, rent_history, renter_fields, select_field, tel_href, text_field,
  upload_button,
};

/// After a delete: remove the files it left behind from storage.
async fn delete_files(
  cx: &Cx,
  deleted: std::result::Result<(String, Vec<String>), String>,
) -> Answer {
  let (summary, keys) = deleted?;
  let state = context::<AppState>(cx);
  if let Some(storage) = &state.config.storage {
    storage.delete_all(&state.http, &keys).await;
  }
  Ok(summary)
}

#[procedure]
#[allow(clippy::too_many_arguments)]
async fn update_renter_proc(
  cx: &Cx,
  id: i32,
  name: String,
  phone: String,
  phone_label: String,
  dob: String,
  age: String,
  address: String,
  opening_balance: String,
  notes: String,
) -> Result<Answer> {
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
  Ok(rooms::update_renter(db, Actor::from_viewer(viewer), id, &input).await)
}

#[procedure]
async fn delete_renter_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_admin(cx).await?;
  let db = &context::<AppState>(cx).db;
  Ok(rooms::delete_renter(db, Actor::from_viewer(viewer), id).await)
}

#[procedure]
async fn add_phone_proc(
  cx: &Cx,
  renter_id: i32,
  phone: String,
  label: String,
  is_primary: bool,
) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let input = PhoneInput {
    phone,
    label,
    is_primary,
  };
  Ok(rooms::add_phone(db, Actor::from_viewer(viewer), renter_id, &input).await)
}

#[procedure]
async fn update_phone_proc(
  cx: &Cx,
  id: i32,
  phone: String,
  label: String,
  is_primary: bool,
) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let input = PhoneInput {
    phone,
    label,
    is_primary,
  };
  Ok(rooms::update_phone(db, Actor::from_viewer(viewer), id, &input).await)
}

#[procedure]
async fn set_primary_phone_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  Ok(rooms::set_primary_phone(db, Actor::from_viewer(viewer), id).await)
}

/// Adders too: a number is part of the profile, which they can also clear with
/// "Edit details". The audit log keeps it.
#[procedure]
async fn delete_phone_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  Ok(rooms::delete_phone(db, Actor::from_viewer(viewer), id).await)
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
    rooms::add_document(db, Actor::from_viewer(viewer), renter_id, &input)
      .await
      .map(|summary| format!("{summary}. Now add its photos or PDF.")),
  )
}

#[procedure]
async fn delete_document_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_admin(cx).await?;
  let db = &context::<AppState>(cx).db;
  let deleted = rooms::delete_document(db, Actor::from_viewer(viewer), id).await;
  Ok(delete_files(cx, deleted).await)
}

#[procedure]
async fn delete_file_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_admin(cx).await?;
  let db = &context::<AppState>(cx).db;
  let deleted = rooms::delete_file(db, Actor::from_viewer(viewer), id).await;
  Ok(delete_files(cx, deleted).await)
}

#[procedure]
async fn add_adjustment_proc(
  cx: &Cx,
  renter_id: i32,
  month: String,
  kind: String,
  amount: String,
  reason: String,
) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  Ok(
    rooms::add_adjustment(
      db,
      Actor::from_viewer(viewer),
      renter_id,
      &month,
      &kind,
      &amount,
      &reason,
    )
    .await,
  )
}

#[procedure]
async fn delete_adjustment_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_admin(cx).await?;
  let db = &context::<AppState>(cx).db;
  Ok(rooms::delete_adjustment(db, Actor::from_viewer(viewer), id).await)
}

/// Most months listed under "Months not fully paid".
const DUE_MONTHS: usize = 6;

/// Months not fully paid, latest first. Empty unless the renter owes something: a
/// lump sum tagged to one month leaves others unpaid with nothing due.
fn due_months(ledger: &RenterLedger) -> Vec<&MonthLedger> {
  if ledger.balance <= 0 {
    return Vec::new();
  }
  ledger
    .months
    .iter()
    .rev()
    .filter(|m| matches!(m.status, MonthStatus::Unpaid | MonthStatus::Partial))
    .collect()
}

/// `₹2,000 unpaid`, `₹500 left of ₹2,000`.
fn due_text(month: &MonthLedger) -> String {
  if month.paid > 0 {
    format!(
      "{} left of {}",
      inr(month.expected - month.paid),
      inr(month.expected)
    )
  } else {
    format!("{} unpaid", inr(month.expected))
  }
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
  let is_admin = viewer.access.is_admin();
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
  let e_phone_label = signal(cx, String::new);
  let e_dob = signal(cx, String::new);
  let e_age = signal(cx, String::new);
  let e_address = signal(cx, String::new);
  let e_opening = signal(cx, String::new);
  let e_notes = signal(cx, String::new);
  // Add or edit a phone number: two dialogs, one set of fields.
  let pa_open = signal(cx, || false);
  let pe_open = signal(cx, || false);
  let p_saving = signal(cx, || false);
  let p_error = signal(cx, String::new);
  let p_id = signal(cx, || 0i32);
  let p_phone = signal(cx, String::new);
  let p_label = signal(cx, String::new);
  let p_primary = signal(cx, || false);
  let p_always_primary = signal(cx, || false);
  // Make a phone number the primary one. No dialog: in its `submit!` this also stands
  // in for the "open" signal.
  let ps_busy = signal(cx, || false);
  // Remove a phone number.
  let pd_open = signal(cx, || false);
  let pd_saving = signal(cx, || false);
  let pd_id = signal(cx, || 0i32);
  let pd_title = signal(cx, String::new);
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
  // Add an override or adjustment.
  let j_open = signal(cx, || false);
  let j_saving = signal(cx, || false);
  let j_error = signal(cx, String::new);
  let j_kind = signal(cx, || "override".to_owned());
  let j_month = signal(cx, String::new);
  let j_amount = signal(cx, String::new);
  let j_reason = signal(cx, String::new);
  // Delete an override or adjustment.
  let jd_open = signal(cx, || false);
  let jd_saving = signal(cx, || false);
  let jd_id = signal(cx, || 0i32);
  let jd_title = signal(cx, String::new);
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
  let primary_phone = detail.phones.iter().find(|p| p.is_primary).cloned();
  let no_phones = detail.phones.is_empty();
  let can_add_phone = can_manage && detail.phones.len() < PHONES_PER_RENTER;
  let name_v = renter.name.clone();
  let phone_v = renter.phone.clone().unwrap_or_default();
  let phone_label_v = primary_phone
    .as_ref()
    .and_then(|p| p.label.clone())
    .unwrap_or_default();
  let dob_v = date_value(renter.dob);
  let age_v = if renter.dob.is_some() {
    String::new()
  } else {
    num_value(age)
  };
  let address_v = renter.address.clone().unwrap_or_default();
  let notes_v = renter.notes.clone().unwrap_or_default();
  let opening_v = if renter.opening_balance == 0 {
    String::new()
  } else {
    renter.opening_balance.to_string()
  };
  let month_now = default_month(today());
  let month_j = month_now.clone();
  let ledger = &detail.ledger;
  let (balance_title, balance_tone) = match ledger.balance {
    0 => ("Settled", "text-foreground"),
    b if b > 0 => ("Due (बकाया)", "text-amber-700 dark:text-amber-300"),
    _ => ("Advance credit", "text-emerald-700 dark:text-emerald-300"),
  };
  let balance_text = inr(ledger.balance.abs());
  let balance_until = format!("Up to {}", month_label(&month_now));
  let mut totals: Vec<(&str, String)> = Vec::new();
  if ledger.opening_balance != 0 {
    totals.push(("Opening balance", inr(ledger.opening_balance)));
  }
  totals.push(("Charged", inr(ledger.total_charged)));
  totals.push(("Paid", inr(ledger.total_paid)));
  if ledger.pending_paid > 0 {
    totals.push(("Paid, awaiting approval", inr(ledger.pending_paid)));
  }
  let mut due: Vec<(String, String)> = due_months(ledger)
    .into_iter()
    .map(|m| (month_short(&m.month), due_text(m)))
    .collect();
  let more_due = due.len().saturating_sub(DUE_MONTHS);
  due.truncate(DUE_MONTHS);
  let adjustment_kinds: Vec<(String, String)> = [
    (
      AdjustmentKind::Override,
      "Rent override: replaces one month's rent",
    ),
    (
      AdjustmentKind::Adjustment,
      "Signed adjustment: extra charge or waiver",
    ),
  ]
  .map(|(kind, text)| (kind.slug().to_owned(), text.to_owned()))
  .to_vec();
  let can_delete = is_admin && detail.can_delete();
  let delete_blocked = format!(
    "Cannot delete {}: they have {}. Renters who have been allotted a room or have payments, adjustments, documents, photos or a non-zero opening balance cannot be deleted to prevent data loss.",
    renter.name,
    detail.delete_blockers.join(", ")
  );
  let photo_text = if photo_id > 0 {
    "Change photo"
  } else {
    "Add photo"
  };
  let menu = element_id(cx);
  let doc_types: Vec<(String, String)> = DocumentType::ALL
    .iter()
    .map(|t| (t.slug().to_owned(), t.label().to_owned()))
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
                if let Some(primary) = &primary_phone {
                    <div class="flex flex-wrap items-center gap-x-2 gap-y-1">
                        <a
                            href=(tel_href(&primary.phone))
                            class="inline-flex w-fit items-center gap-1.5 text-sm font-medium text-primary tabular-nums underline-offset-4 hover:underline"
                        >
                            icon(
                                data: iconify_icon!("lucide:phone"),
                                attrs: attributes! { class="size-3.5" }
                            )
                            (&primary.phone)
                        </a>
                        primary_star()
                        if let Some(text) = &primary.label {
                            phone_label_tag(text: text)
                        }
                    </div>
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
                                    e_phone_label.set(phone_label_v.clone());
                                    e_dob.set(dob_v.clone());
                                    e_age.set(age_v.clone());
                                    e_address.set(address_v.clone());
                                    e_opening.set(opening_v.clone());
                                    e_notes.set(notes_v.clone());
                                    e_error.set("".to_owned());
                                    e_open.set(true);
                                })
                            },
                            icon(data: iconify_icon!("lucide:pencil"))
                            "Edit details"
                        )
                        if is_admin && photo_id > 0 {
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
                        if can_delete {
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
                        }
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
        if let Some(address) = &renter.address {
            <div class="flex items-start gap-2 text-sm text-muted-foreground">
                icon(
                    data: iconify_icon!("lucide:map-pin"),
                    attrs: attributes! { class="mt-0.5 size-4 shrink-0" }
                )
                <p class="whitespace-pre-line">(address)</p>
            </div>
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
                        text: photo_text,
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

        // ---- Phone numbers ----
        <section class="flex flex-col gap-2">
            <div class="flex items-center justify-between gap-2">
                <h3 class="text-sm font-semibold">"Phone numbers"</h3>
                if can_add_phone {
                    button(
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        attrs: attributes! {
                            type="button"
                            class="gap-1.5"
                            @click=$(|_e: Event| {
                                p_phone.set("".to_owned());
                                p_label.set("".to_owned());
                                p_primary.set(no_phones);
                                p_always_primary.set(no_phones);
                                p_error.set("".to_owned());
                                pa_open.set(true);
                            })
                        },
                        icon(
                            data: iconify_icon!("lucide:plus"),
                            attrs: attributes! { class="size-3.5" }
                        )
                        "Add phone"
                    )
                }
            </div>
            if no_phones {
                <p
                    class="rounded-lg border border-dashed px-3 py-4 text-center text-sm text-muted-foreground"
                >
                    "No phone numbers yet."
                </p>
            } else {
                <ul class="flex flex-col divide-y rounded-lg border">
                    #[key(phone.id)]
                    for phone in &detail.phones {
                        let phone_id = phone.id;
                        let is_primary = phone.is_primary;
                        let number = phone.phone.clone();
                        let label_v = phone.label.clone().unwrap_or_default();
                        let remove_title = phone_text(
                            &phone.phone,
                            phone.label.as_deref(),
                        );
                        <li class="flex items-center gap-2.5 px-3 py-2">
                            if is_primary {
                                primary_star()
                            } else {
                                icon(
                                    data: iconify_icon!("lucide:phone"),
                                    attrs: attributes! { class="size-3.5 shrink-0 text-muted-foreground" }
                                )
                            }
                            <div
                                class="flex min-w-0 flex-1 flex-wrap items-center gap-x-2 gap-y-1"
                            >
                                <a
                                    href=(tel_href(&phone.phone))
                                    class="text-sm font-medium tabular-nums underline-offset-4 hover:underline"
                                >
                                    (&phone.phone)
                                </a>
                                if is_primary {
                                    <span
                                        class="rounded-md border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 text-xs text-amber-800 dark:text-amber-300"
                                    >
                                        "Primary"
                                    </span>
                                }
                                if let Some(text) = &phone.label {
                                    phone_label_tag(text: text)
                                }
                            </div>
                            if can_manage {
                                <div class="flex shrink-0 items-center">
                                    if !is_primary {
                                        button(
                                            variant: ButtonVariant::Ghost,
                                            size: ButtonSize::Icon,
                                            attrs: attributes! {
                                                type="button"
                                                aria-label="Set as primary"
                                                title="Set as primary"
                                                class="[&]:size-8 text-muted-foreground hover:text-amber-500"
                                                :disabled=$(ps_busy.get())
                                                @click=(submit!(
                                                    (ps_busy, ps_busy, toast, version)
                                                    set_primary_phone_proc(phone_id);
                                                    ok "Primary number";
                                                    failed "Could not set as primary"
                                                ))
                                            },
                                            icon(
                                                data: iconify_icon!("lucide:star"),
                                                attrs: attributes! { class="size-4" }
                                            )
                                        )
                                    }
                                    button(
                                        variant: ButtonVariant::Ghost,
                                        size: ButtonSize::Icon,
                                        attrs: attributes! {
                                            type="button"
                                            aria-label="Edit phone"
                                            title="Edit"
                                            class="[&]:size-8 text-muted-foreground"
                                            @click=$(|_e: Event| {
                                                p_id.set(phone_id);
                                                p_phone.set(number.clone());
                                                p_label.set(label_v.clone());
                                                p_primary.set(is_primary);
                                                p_always_primary.set(is_primary);
                                                p_error.set("".to_owned());
                                                pe_open.set(true);
                                            })
                                        },
                                        icon(
                                            data: iconify_icon!("lucide:pencil"),
                                            attrs: attributes! { class="size-4" }
                                        )
                                    )
                                    button(
                                        variant: ButtonVariant::Ghost,
                                        size: ButtonSize::Icon,
                                        attrs: attributes! {
                                            type="button"
                                            aria-label="Remove phone"
                                            title="Remove"
                                            class="[&]:size-8 text-muted-foreground hover:text-destructive"
                                            @click=$(|_e: Event| {
                                                pd_id.set(phone_id);
                                                pd_title.set(remove_title.clone());
                                                pd_open.set(true);
                                            })
                                        },
                                        icon(
                                            data: iconify_icon!("lucide:trash-2"),
                                            attrs: attributes! { class="size-4" }
                                        )
                                    )
                                </div>
                            }
                        </li>
                    }
                </ul>
            }
        </section>

        // ---- Billing ----
        <section class="flex flex-col gap-2">
            <h3 class="text-sm font-semibold">"Billing & dues"</h3>
            <div class="flex flex-col gap-3 rounded-lg border bg-background/60 p-3">
                <div class="flex items-end justify-between gap-3">
                    <div class="flex flex-col">
                        <span class="text-xs text-muted-foreground">
                            (balance_title)
                        </span>
                        <span
                            class=(format!(
                                "text-2xl leading-tight font-semibold tracking-tight tabular-nums {balance_tone}",
                            ))
                        >
                            (&balance_text)
                        </span>
                    </div>
                    <span class="text-xs text-muted-foreground">(&balance_until)</span>
                </div>
                <dl class="grid grid-cols-2 gap-3">
                    for (title, value) in &totals {
                        <div class="flex flex-col">
                            <dt class="text-xs text-muted-foreground">(*title)</dt>
                            <dd class="text-sm font-medium tabular-nums">(value)</dd>
                        </div>
                    }
                </dl>
                if !due.is_empty() {
                    <div class="flex flex-col gap-1 border-t pt-3">
                        <span class="text-xs text-muted-foreground">
                            "Months not fully paid"
                        </span>
                        <ul class="flex flex-col gap-0.5 text-sm tabular-nums">
                            for (month, left) in &due {
                                <li class="flex justify-between gap-3">
                                    <span>(month)</span>
                                    <span class="text-amber-700 dark:text-amber-300">
                                        (left)
                                    </span>
                                </li>
                            }
                        </ul>
                        if more_due > 0 {
                            <span class="text-xs text-muted-foreground">
                                "and "
                                (more_due)
                                " earlier"
                            </span>
                        }
                    </div>
                }
            </div>
        </section>

        // ---- Overrides and adjustments ----
        <section class="flex flex-col gap-2">
            <div class="flex items-center justify-between gap-2">
                <h3 class="text-sm font-semibold">"Overrides & adjustments"</h3>
                if can_manage {
                    button(
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        attrs: attributes! {
                            type="button"
                            class="gap-1.5"
                            @click=$(|_e: Event| {
                                j_kind.set("override".to_owned());
                                j_month.set(month_j.clone());
                                j_amount.set("".to_owned());
                                j_reason.set("".to_owned());
                                j_error.set("".to_owned());
                                j_open.set(true);
                            })
                        },
                        icon(
                            data: iconify_icon!("lucide:plus"),
                            attrs: attributes! { class="size-3.5" }
                        )
                        "Add adjustment"
                    )
                }
            </div>
            if detail.adjustments.is_empty() {
                <p
                    class="rounded-lg border border-dashed px-3 py-4 text-center text-sm text-muted-foreground"
                >
                    "None. Rent is charged as agreed."
                </p>
            } else {
                <ul class="flex flex-col divide-y rounded-lg border">
                    #[key(adjustment.id)]
                    for adjustment in &detail.adjustments {
                        let adjustment_id = adjustment.id;
                        let month = month_short(&adjustment.month);
                        let kind = adjustment.kind.label();
                        let (amount, tone) = match adjustment.kind {
                            AdjustmentKind::Override => {
                                (inr(adjustment.amount.into()), "text-foreground")
                            }
                            AdjustmentKind::Adjustment if adjustment.amount < 0 => {
                                (
                                    signed_inr(adjustment.amount),
                                    "text-emerald-700 dark:text-emerald-300",
                                )
                            }
                            AdjustmentKind::Adjustment => {
                                (
                                    signed_inr(adjustment.amount),
                                    "text-amber-700 dark:text-amber-300",
                                )
                            }
                        };
                        let delete_title = format!("{kind} {amount} for {month}");
                        <li class="flex items-center gap-2 px-3 py-2">
                            <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                                <div class="flex flex-wrap items-center gap-2">
                                    <span class="text-sm font-medium tabular-nums">
                                        (&month)
                                    </span>
                                    <span
                                        class="rounded-md border px-1.5 py-0.5 text-xs text-muted-foreground"
                                    >
                                        (kind)
                                    </span>
                                </div>
                                if let Some(reason) = &adjustment.reason {
                                    <span
                                        class="text-xs break-words whitespace-pre-line text-muted-foreground"
                                    >
                                        (reason)
                                    </span>
                                }
                            </div>
                            <span
                                class=(format!(
                                    "shrink-0 text-sm font-semibold tabular-nums {tone}",
                                ))
                            >
                                (&amount)
                            </span>
                            if is_admin {
                                button(
                                    variant: ButtonVariant::Ghost,
                                    size: ButtonSize::Icon,
                                    attrs: attributes! {
                                        type="button"
                                        aria-label="Delete adjustment"
                                        title="Delete adjustment"
                                        class="[&]:size-8 text-muted-foreground hover:text-destructive"
                                        @click=$(|_e: Event| {
                                            jd_id.set(adjustment_id);
                                            jd_title.set(delete_title.clone());
                                            jd_open.set(true);
                                        })
                                    },
                                    icon(
                                        data: iconify_icon!("lucide:trash-2"),
                                        attrs: attributes! { class="size-4" }
                                    )
                                )
                            }
                        </li>
                    }
                </ul>
            }
        </section>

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
                                if is_admin {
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
                                            if is_admin {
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
                        let rent = format!(
                            "{}/mo",
                            inr(
                                effective_stay_rent(stay, &detail.rent_changes, &month_now).into(

                                ),
                            ),
                        );
                        let billing = billing_label(stay);
                        let changes: Vec<tenancy_rent_changes::Model> = detail
                            .rent_changes
                            .iter()
                            .filter(|c| c.tenancy_id == stay.id)
                            .cloned()
                            .collect();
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
                                    let c = code.clone();
                                    // Keep the room on refresh.
                                    let _js = raw!(
                                        "window.history.replaceState(null, '', '/rooms?view=plan&room=' + encodeURIComponent(${c}.toString()));",
                                        drop(c),
                                    );
                                })
                            >
                                (&stay.room_code)
                            </button>
                            <div class="flex min-w-0 flex-col">
                                <span class="text-sm tabular-nums">(&period)</span>
                                <span class="text-xs text-muted-foreground tabular-nums">
                                    (&rent)
                                    " · "
                                    (&billing)
                                </span>
                                rent_history(
                                    start_rent: stay.monthly_rent,
                                    changes: &changes
                                )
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

        // ---- Danger zone ----
        if is_admin {
            <section
                class="flex flex-col gap-3 rounded-lg border border-destructive/30 p-3"
            >
                <h3
                    class="inline-flex items-center gap-1.5 text-sm font-semibold text-destructive"
                >
                    icon(
                        data: iconify_icon!("lucide:triangle-alert"),
                        attrs: attributes! { class="size-4" }
                    )
                    "Danger zone"
                </h3>
                if can_delete {
                    <p class="text-sm text-muted-foreground">
                        "No stays, payments, adjustments or documents are linked to this renter. Deleting permanently removes their profile."
                    </p>
                    button(
                        variant: ButtonVariant::Destructive,
                        size: ButtonSize::Sm,
                        attrs: attributes! {
                            type="button"
                            class="gap-1.5 self-start"
                            @click=$(|_e: Event| x_open.set(true))
                        },
                        icon(
                            data: iconify_icon!("lucide:trash-2"),
                            attrs: attributes! { class="size-4" }
                        )
                        "Delete renter"
                    )
                } else {
                    <p
                        id="renter-delete-blocked"
                        class="rounded-lg bg-muted/50 px-3 py-2 text-sm text-muted-foreground"
                    >
                        (&delete_blocked)
                    </p>
                    button(
                        variant: ButtonVariant::Destructive,
                        size: ButtonSize::Sm,
                        attrs: attributes! {
                            type="button"
                            class="gap-1.5 self-start"
                            disabled=""
                            aria-describedby="renter-delete-blocked"
                        },
                        icon(
                            data: iconify_icon!("lucide:trash-2"),
                            attrs: attributes! { class="size-4" }
                        )
                        "Delete renter"
                    )
                }
            </section>
        }
    </div>

    // Borrowed: the nested `view!`s would move them.
    let (dd_title, df_title, jd_title) = (&dd_title, &df_title, &jd_title);
    let pd_title = &pd_title;
    let (renter, photo_src) = (&renter, &photo_src);

    // ---------------- Edit details ----------------
    form_dialog(
        id: "renter-edit-dialog",
        open: &e_open,
        saving: &e_saving,
        error: Some(&e_error),
        wide: true,
        title: view! { "Edit details" },
        description: view! {
            "Only the name is needed. With a date of birth the age is worked out from it."
        },
        submit_text: "Save",
        glyph: Some(iconify_icon!("lucide:check")),
        submit: attributes! {
            @click=(submit!(
                (e_open, e_saving, toast, version)
                update_renter_proc(
                    id,
                    e_name.get(),
                    e_phone.get(),
                    e_phone_label.get(),
                    e_dob.get(),
                    e_age.get(),
                    e_address.get(),
                    e_opening.get(),
                    e_notes.get()
                );
                ok "Renter updated";
                error e_error
            ))
        },
        <div class="flex flex-col gap-4">
            if storage_ready {
                <div class="flex flex-wrap items-center gap-3">
                    if let Some(src) = photo_src {
                        <img
                            src=(src)
                            alt=(&photo_title)
                            class="size-12 shrink-0 rounded-lg border bg-muted object-cover"
                        >
                    } else {
                        <span
                            class="inline-flex size-12 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-base font-semibold text-primary"
                        >
                            (initials(&renter.name))
                        </span>
                    }
                    <div class="flex flex-col gap-1.5">
                        <span class="text-sm font-medium">"Photo"</span>
                        upload_button(
                            url: &upload_photo,
                            mode: "photo",
                            title: &photo_title,
                            text: photo_text,
                            small: true
                        )
                    </div>
                </div>
            }
            renter_fields(
                prefix: "renter-edit",
                name: &e_name,
                phone: &e_phone,
                phone_label: &e_phone_label,
                dob: &e_dob,
                age: &e_age,
                address: &e_address,
                opening_balance: &e_opening,
                notes: &e_notes
            )
        </div>
    )

    if can_manage {
        // ---------------- Add a phone number ----------------
        form_dialog(
            id: "phone-add-dialog",
            open: &pa_open,
            saving: &p_saving,
            error: Some(&p_error),
            title: view! { "Add a phone number" },
            description: view! {
                "Theirs or a family member's. The primary number is the one shown in lists."
            },
            submit_text: "Add",
            glyph: Some(iconify_icon!("lucide:check")),
            submit: attributes! {
                @click=(submit!(
                    (pa_open, p_saving, toast, version)
                    add_phone_proc(id, p_phone.get(), p_label.get(), p_primary.get());
                    ok "Phone added";
                    error p_error
                ))
            },
            phone_fields(
                prefix: "phone-add",
                phone: &p_phone,
                label_text: &p_label,
                primary: &p_primary,
                always_primary: &p_always_primary
            )
        )

        // ---------------- Edit a phone number ----------------
        form_dialog(
            id: "phone-edit-dialog",
            open: &pe_open,
            saving: &p_saving,
            error: Some(&p_error),
            title: view! { "Edit phone number" },
            description: view! { "The primary number is the one shown in lists." },
            submit_text: "Save",
            glyph: Some(iconify_icon!("lucide:check")),
            submit: attributes! {
                @click=(submit!(
                    (pe_open, p_saving, toast, version)
                    update_phone_proc(
                        p_id.get(),
                        p_phone.get(),
                        p_label.get(),
                        p_primary.get()
                    );
                    ok "Phone updated";
                    error p_error
                ))
            },
            phone_fields(
                prefix: "phone-edit",
                phone: &p_phone,
                label_text: &p_label,
                primary: &p_primary,
                always_primary: &p_always_primary
            )
        )

        // ---------------- Remove a phone number ----------------
        form_dialog(
            id: "phone-delete-dialog",
            open: &pd_open,
            saving: &pd_saving,
            alert: true,
            tone: Tone::Danger,
            title: view! { "Remove this phone number?" },
            description: view! {
                <span class="font-medium text-foreground">$(pd_title.get())</span>
                ". If it is the primary number, the next one takes its place."
            },
            submit_text: "Remove",
            glyph: Some(iconify_icon!("lucide:trash-2")),
            submit: attributes! {
                @click=(submit!(
                    (pd_open, pd_saving, toast, version)
                    delete_phone_proc(pd_id.get());
                    ok "Phone removed";
                    failed "Could not remove"
                ))
            }
        )
    }

    // ---------------- Add an override or adjustment ----------------
    form_dialog(
        id: "adjustment-dialog",
        open: &j_open,
        saving: &j_saving,
        error: Some(&j_error),
        title: view! { "Add adjustment" },
        description: view! {
            "A one-off change to what they owe for a month. For a lasting change, use Change rent on their room."
        },
        submit_text: "Add",
        glyph: Some(iconify_icon!("lucide:check")),
        submit: attributes! {
            @click=(submit!(
                (j_open, j_saving, toast, version)
                add_adjustment_proc(
                    id,
                    j_month.get(),
                    j_kind.get(),
                    j_amount.get(),
                    j_reason.get()
                );
                ok "Adjustment added";
                error j_error
            ))
        },
        <div class="flex flex-col gap-4">
            select_field(
                id: "adjustment-kind",
                title: "Kind",
                value: &j_kind,
                options: &adjustment_kinds
            )
            <div class="grid grid-cols-2 gap-3">
                text_field(
                    id: "adjustment-month",
                    title: "Month",
                    value: &j_month,
                    kind: Some("month"),
                    placeholder: Some("YYYY-MM"),
                    required: true
                )
                money_field(
                    id: "adjustment-amount",
                    title: "Amount",
                    value: &j_amount,
                    required: true,
                    signed: true
                )
            </div>
            <p class="text-xs text-muted-foreground">
                <span :hidden=$(j_kind.get() != "override")>
                    "The whole rent for that month, for all their rooms together. ₹0 waives it."
                </span>
                <span :hidden=$(j_kind.get() == "override")>
                    "On top of the rent: 500 for an extra charge, -500 for a waiver or write-off."
                </span>
            </p>
            text_field(
                id: "adjustment-reason",
                title: "Reason",
                value: &j_reason,
                placeholder: Some("e.g. Away for half the month")
            )
        </div>
    )

    // ---------------- Delete an override or adjustment ----------------
    if is_admin {
        form_dialog(
            id: "adjustment-delete-dialog",
            open: &jd_open,
            saving: &jd_saving,
            alert: true,
            tone: Tone::Danger,
            title: view! { "Delete this adjustment?" },
            description: view! {
                <span class="font-medium text-foreground">$(jd_title.get())</span>
                ". What they owe changes accordingly."
            },
            submit_text: "Delete",
            glyph: Some(iconify_icon!("lucide:trash-2")),
            submit: attributes! {
                @click=(submit!(
                    (jd_open, jd_saving, toast, version)
                    delete_adjustment_proc(jd_id.get());
                    ok "Adjustment deleted";
                    failed "Could not delete"
                ))
            }
        )
    }

    // ---------------- Add document ----------------
    form_dialog(
        id: "document-dialog",
        open: &doc_open,
        saving: &doc_saving,
        error: Some(&doc_error),
        title: view! { "Add a document" },
        description: view! {
            "Add it first, then upload its photos (front and back) or a PDF."
        },
        submit_text: "Add",
        glyph: Some(iconify_icon!("lucide:check")),
        submit: attributes! {
            @click=(submit!(
                (doc_open, doc_saving, toast, version)
                add_document_proc(
                    id,
                    doc_type.get(),
                    if doc_type.get() == "other" { doc_label.get() } else { "".to_owned() },
                    doc_number.get()
                );
                ok "Document added";
                error doc_error
            ))
        },
        <div class="flex flex-col gap-4">
            select_field(
                id: "document-type",
                title: "Type",
                value: &doc_type,
                options: &doc_types
            )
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
    )

    // ---------------- Delete document ----------------
    if is_admin {
        form_dialog(
            id: "document-delete-dialog",
            open: &dd_open,
            saving: &dd_saving,
            alert: true,
            tone: Tone::Danger,
            title: view! { "Delete this document?" },
            description: view! {
                <span class="font-medium text-foreground">$(dd_title.get())</span>
                " and all its files are deleted for good."
            },
            submit_text: "Delete",
            glyph: Some(iconify_icon!("lucide:trash-2")),
            submit: attributes! {
                @click=(submit!(
                    (dd_open, dd_saving, toast, version)
                    delete_document_proc(dd_id.get());
                    ok "Document deleted";
                    failed "Could not delete"
                ))
            }
        )

        // ---------------- Delete file / photo ----------------
        form_dialog(
            id: "file-delete-dialog",
            open: &df_open,
            saving: &df_saving,
            alert: true,
            tone: Tone::Danger,
            title: view! { "Remove this file?" },
            description: view! {
                "Remove "
                <span class="font-medium text-foreground">$(df_title.get())</span>
                ". It is deleted for good."
            },
            submit_text: "Remove",
            glyph: Some(iconify_icon!("lucide:trash-2")),
            submit: attributes! {
                @click=(submit!(
                    (df_open, df_saving, toast, version)
                    delete_file_proc(df_id.get());
                    ok "File removed";
                    failed "Could not remove"
                ))
            }
        )
    }

    // ---------------- Delete renter ----------------
    if is_admin && can_delete {
        form_dialog(
            id: "renter-delete-dialog",
            open: &x_open,
            saving: &x_saving,
            alert: true,
            tone: Tone::Danger,
            title: view! {
                "Delete "
                (&renter.name)
                "?"
            },
            description: view! {
                "This permanently deletes their profile (name, phone, age, notes and opening balance) and can't be undone. Only delete renters added by mistake."
            },
            submit_text: "Delete",
            glyph: Some(iconify_icon!("lucide:trash-2")),
            submit: attributes! {
                @click=(submit!(
                    (x_open, x_saving, toast, version)
                    delete_renter_proc(id);
                    ok "Renter deleted";
                    failed "Could not delete";
                    then {
                        renter_sel.set(0i32);
                        let _js = raw!(
                            "window.history.replaceState(null, '', '/rooms?view=renters');",
                            (),
                        );
                    }
                ))
            }
        )
    }
}
.boxed())
}

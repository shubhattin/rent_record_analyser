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
use crate::features::lang::{Msg, date_label, month_label, short_month_label, shown};
use crate::features::records::{default_month, inr, today};
use crate::features::rooms::{
  self, ActivityScope, DocumentInput, PHONES_PER_RENTER, PhoneInput, RenterInput, current_age,
  document_name, period_text, phone_text, signed_inr,
};
use crate::state::AppState;
use crate::views::rooms::activity::activity_list;
use crate::views::rooms::widgets::{
  Answer, billing_label, date_value, money_field, num_value, phone_fields, phone_label_tag,
  primary_star, rent_history, renter_fields, select_field, tel_href, text_field, upload_button,
};
use crate::{t, tr};

/// After a delete: remove the files it left behind from storage.
async fn delete_files(cx: &Cx, deleted: std::result::Result<(Msg, Vec<String>), Msg>) -> Answer {
  let (summary, keys) = deleted.map_err(|e| e.text(cx))?;
  let state = context::<AppState>(cx);
  if let Some(storage) = &state.config.storage {
    storage.delete_all(&state.http, &keys).await;
  }
  Ok(summary.text(cx))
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
  let done = rooms::update_renter(db, Actor::from_viewer(viewer), id, &input).await;
  Ok(shown(cx, done))
}

#[procedure]
async fn delete_renter_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_admin(cx).await?;
  let db = &context::<AppState>(cx).db;
  let done = rooms::delete_renter(db, Actor::from_viewer(viewer), id).await;
  Ok(shown(cx, done))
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
  let done = rooms::add_phone(db, Actor::from_viewer(viewer), renter_id, &input).await;
  Ok(shown(cx, done))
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
  let done = rooms::update_phone(db, Actor::from_viewer(viewer), id, &input).await;
  Ok(shown(cx, done))
}

#[procedure]
async fn set_primary_phone_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let done = rooms::set_primary_phone(db, Actor::from_viewer(viewer), id).await;
  Ok(shown(cx, done))
}

/// Adders too: a number is part of the profile, which they can also clear with
/// "Edit details". The audit log keeps it.
#[procedure]
async fn delete_phone_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_adder(cx).await?;
  let db = &context::<AppState>(cx).db;
  let done = rooms::delete_phone(db, Actor::from_viewer(viewer), id).await;
  Ok(shown(cx, done))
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
  let done = rooms::add_document(db, Actor::from_viewer(viewer), renter_id, &input).await;
  Ok(shown(cx, done).map(|done| tr!(cx, document_added_next, done)))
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
  let done = rooms::add_adjustment(
    db,
    Actor::from_viewer(viewer),
    renter_id,
    &month,
    &kind,
    &amount,
    &reason,
  )
  .await;
  Ok(shown(cx, done))
}

#[procedure]
async fn delete_adjustment_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_admin(cx).await?;
  let db = &context::<AppState>(cx).db;
  let done = rooms::delete_adjustment(db, Actor::from_viewer(viewer), id).await;
  Ok(shown(cx, done))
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
fn due_text(cx: &Cx, month: &MonthLedger) -> String {
  if month.paid > 0 {
    tr!(
      cx,
      renter_due_left,
      left: inr(month.expected - month.paid),
      total: inr(month.expected),
    )
  } else {
    tr!(cx, renter_due_unpaid, amount: inr(month.expected))
  }
}

fn name_of(cx: &Cx, names: &HashMap<String, String>, user_id: &str) -> String {
  names
    .get(user_id)
    .cloned()
    .unwrap_or_else(|| tr!(cx, renter_added_someone))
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
    Err(e) => (Some(e.text(cx)), None),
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
    let load_failed = tr!(cx, renter_load_failed);
    let pick_title = tr!(cx, renter_pick);
    let pick_hint = tr!(cx, renter_pick.hint);
    let none_title = tr!(cx, renter_none);
    let none_hint = tr!(cx, renter_none.hint);
    return Ok(
      view! {
        <div class="rounded-xl border bg-card shadow-xs">
            if let Some(error) = &error {
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: &load_failed,
                    description: Some(error.as_str())
                )
            } else if id == 0 {
                empty(
                    icon_data: iconify_icon!("lucide:id-card"),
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

  let renter = detail.renter.clone();
  let age = current_age(&renter, today());
  let mut facts: Vec<(String, String)> = Vec::new();
  if let Some(dob) = renter.dob {
    facts.push((tr!(cx, renter_born), date_label(cx, dob)));
  }
  if let Some(age) = age {
    facts.push((
      tr!(cx, field_age),
      if renter.dob.is_some() {
        format!("{age}")
      } else {
        tr!(cx, renter_about_age, age)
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
    tr!(cx, renter_not_here)
  } else {
    tr!(cx, room_name, code: current_rooms.join(", "))
  };
  let added = tr!(
    cx,
    renter_added_by,
    name: name_of(cx, &names, &renter.created_by),
    date: date_label(cx, renter.created_at.date_naive()),
  );
  let photo_src = detail.photo.as_ref().map(|p| file_url(p.id));
  let photo_id = detail.photo.as_ref().map(|p| p.id).unwrap_or(0);
  let upload_photo = format!("/api/rooms/upload?renter={id}");
  let photo_title = tr!(cx, renter_photo_of, name: renter.name.as_str());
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
    0 => (tr!(cx, renter_settled), "text-foreground"),
    b if b > 0 => (tr!(cx, renter_due), "text-amber-700 dark:text-amber-300"),
    _ => (
      tr!(cx, fig_advance),
      "text-emerald-700 dark:text-emerald-300",
    ),
  };
  let balance_text = inr(ledger.balance.abs());
  let balance_until = tr!(cx, renter_up_to, month: month_label(cx, &month_now));
  let mut totals: Vec<(String, String)> = Vec::new();
  if ledger.opening_balance != 0 {
    totals.push((
      tr!(cx, rooms_field, what: "opening_balance"),
      inr(ledger.opening_balance),
    ));
  }
  totals.push((tr!(cx, renter_charged), inr(ledger.total_charged)));
  totals.push((tr!(cx, renter_paid), inr(ledger.total_paid)));
  if ledger.pending_paid > 0 {
    totals.push((tr!(cx, renter_paid_pending), inr(ledger.pending_paid)));
  }
  let mut due: Vec<(String, String)> = due_months(ledger)
    .into_iter()
    .map(|m| (short_month_label(cx, &m.month), due_text(cx, m)))
    .collect();
  let more_due = due.len().saturating_sub(DUE_MONTHS);
  due.truncate(DUE_MONTHS);
  let adjustment_kinds: Vec<(String, String)> =
    [AdjustmentKind::Override, AdjustmentKind::Adjustment]
      .map(|kind| {
        let kind = kind.slug();
        (kind.to_owned(), tr!(cx, adjustment_choice, kind))
      })
      .to_vec();
  let can_delete = is_admin && detail.can_delete();
  let delete_blocked = tr!(
    cx,
    renter_delete_blocked,
    name: renter.name.as_str(),
    list: Msg::join(detail.delete_blockers.clone()).text(cx),
  );
  let photo_text = if photo_id > 0 {
    tr!(cx, renter_photo_change)
  } else {
    tr!(cx, renter_photo_add)
  };
  // Texts passed as `&str` props or captured by the buttons.
  let l_their_photo = tr!(cx, renter_their_photo);
  let l_primary = tr!(cx, field_primary);
  let l_primary_failed = tr!(cx, phone_primary_failed);
  let l_add_file = tr!(cx, file_add);
  let l_add_page = tr!(cx, file_add_page);
  let l_save = tr!(cx, common_save);
  let l_renter_updated = tr!(cx, renter_updated);
  let l_add = tr!(cx, common_add);
  let l_phone_added = tr!(cx, phone_added);
  let l_phone_updated = tr!(cx, phone_updated);
  let l_remove = tr!(cx, common_remove);
  let l_phone_removed = tr!(cx, phone_removed);
  let l_remove_failed = tr!(cx, users_remove_failed);
  let l_adjustment_added = tr!(cx, adjustment_added);
  let l_kind = tr!(cx, holds_kind);
  let l_month = tr!(cx, adjustment_month);
  let l_amount = tr!(cx, record_field, field: "amount");
  let l_reason = tr!(cx, rooms_field, what: "reason");
  let l_reason_example = tr!(cx, adjustment_reason_hint);
  let l_delete = tr!(cx, common_delete);
  let l_adjustment_deleted = tr!(cx, adjustment_deleted);
  let l_delete_failed = tr!(cx, common_delete_failed);
  let l_document_added = tr!(cx, document_added);
  let l_type = tr!(cx, record_field, field: "type");
  let l_document_name = tr!(cx, document_name);
  let l_document_example = tr!(cx, document_name.placeholder);
  let l_number = tr!(cx, rooms_field, what: "number");
  let l_number_hint = tr!(cx, document_number_hint);
  let l_document_deleted = tr!(cx, document_deleted);
  let l_file_removed = tr!(cx, file_removed);
  let l_renter_deleted = tr!(cx, renter_deleted);
  let menu = element_id(cx);
  let doc_types: Vec<(String, String)> = DocumentType::ALL
    .iter()
    .map(|t| (t.slug().to_owned(), tr!(cx, document_type, kind: t.slug())))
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
                    title=(t!(renter_photo_open))
                >
                    <img
                        src=(src)
                        alt=(&photo_title)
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
                            aria-label=(t!(renter_actions))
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
                            (t!(renter_edit))
                        )
                        if is_admin && photo_id > 0 {
                            dropdown_menu_item(
                                close: Some(&menu),
                                attrs: attributes! {
                                    @click=$(|_e: Event| {
                                        df_id.set(photo_id);
                                        df_title.set(l_their_photo.clone());
                                        df_open.set(true);
                                    })
                                },
                                icon(data: iconify_icon!("lucide:image-off"))
                                (t!(renter_photo_remove))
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
                                (t!(renter_delete))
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
                        <dt class="text-xs text-muted-foreground">(title)</dt>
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
                        text: &photo_text,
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
                    (t!(document_add))
                )
            </div>
            if !storage_ready {
                <p class="text-xs text-muted-foreground">(t!(renter_no_storage))</p>
            }
        }
        <p class="text-xs text-muted-foreground">(&added)</p>

        // ---- Phone numbers ----
        <section class="flex flex-col gap-2">
            <div class="flex items-center justify-between gap-2">
                <h3 class="text-sm font-semibold">(t!(renter_phones))</h3>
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
                        (t!(phone_add))
                    )
                }
            </div>
            if no_phones {
                <p
                    class="rounded-lg border border-dashed px-3 py-4 text-center text-sm text-muted-foreground"
                >
                    (t!(renter_no_phones))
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
                                        (t!(phone_primary))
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
                                                aria-label=(t!(field_set_primary))
                                                title=(t!(field_set_primary))
                                                class="[&]:size-8 text-muted-foreground hover:text-amber-500"
                                                :disabled=$(ps_busy.get())
                                                @click=(submit!(
                                                    (ps_busy, ps_busy, toast, version)
                                                    set_primary_phone_proc(phone_id);
                                                    ok l_primary;
                                                    failed l_primary_failed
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
                                            aria-label=(t!(phone_edit))
                                            title=(t!(common_edit))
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
                                            aria-label=(t!(phone_remove))
                                            title=(t!(common_remove))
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
            <h3 class="text-sm font-semibold">(t!(renter_billing))</h3>
            <div class="flex flex-col gap-3 rounded-lg border bg-background/60 p-3">
                <div class="flex items-end justify-between gap-3">
                    <div class="flex flex-col">
                        <span class="text-xs text-muted-foreground">
                            (&balance_title)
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
                            <dt class="text-xs text-muted-foreground">(title)</dt>
                            <dd class="text-sm font-medium tabular-nums">(value)</dd>
                        </div>
                    }
                </dl>
                if !due.is_empty() {
                    <div class="flex flex-col gap-1 border-t pt-3">
                        <span class="text-xs text-muted-foreground">
                            (t!(renter_due_months))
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
                                (t!(renter_due_more, count: more_due))
                            </span>
                        }
                    </div>
                }
            </div>
        </section>

        // ---- Overrides and adjustments ----
        <section class="flex flex-col gap-2">
            <div class="flex items-center justify-between gap-2">
                <h3 class="text-sm font-semibold">(t!(renter_adjustments))</h3>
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
                        (t!(adjustment_add))
                    )
                }
            </div>
            if detail.adjustments.is_empty() {
                <p
                    class="rounded-lg border border-dashed px-3 py-4 text-center text-sm text-muted-foreground"
                >
                    (t!(renter_no_adjustments))
                </p>
            } else {
                <ul class="flex flex-col divide-y rounded-lg border">
                    #[key(adjustment.id)]
                    for adjustment in &detail.adjustments {
                        let adjustment_id = adjustment.id;
                        let month = short_month_label(cx, &adjustment.month);
                        let kind = tr!(cx, adjustment_kind, kind: adjustment.kind.slug());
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
                        let delete_title = tr!(
                            cx,
                            adjustment_summary,
                            kind: adjustment.kind.slug(),
                            amount: amount.as_str(),
                            month: month.as_str(),
                        );
                        <li class="flex items-center gap-2 px-3 py-2">
                            <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                                <div class="flex flex-wrap items-center gap-2">
                                    <span class="text-sm font-medium tabular-nums">
                                        (&month)
                                    </span>
                                    <span
                                        class="rounded-md border px-1.5 py-0.5 text-xs text-muted-foreground"
                                    >
                                        (&kind)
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
                                        aria-label=(t!(adjustment_delete))
                                        title=(t!(adjustment_delete))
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
            <h3 class="text-sm font-semibold">
                (t!(audit_entity, entity: "document"))
            </h3>
            if detail.documents.is_empty() {
                <p
                    class="rounded-lg border border-dashed px-3 py-4 text-center text-sm text-muted-foreground"
                >
                    (t!(renter_no_documents))
                </p>
            } else {
                <ul class="flex flex-col gap-3">
                    #[key(doc.doc.id)]
                    for doc in &detail.documents {
                        let title = document_name(
                            cx,
                            doc.doc.doc_type,
                            doc.doc.label.as_deref(),
                        );
                        let doc_id = doc.doc.id;
                        let delete_title = title.clone();
                        let upload_url = format!(
                            "/api/rooms/upload?renter={id}&document={doc_id}",
                        );
                        let upload_title = tr!(
                            cx,
                            document_of,
                            title: title.as_str(),
                            name: renter.name.as_str(),
                        );
                        let by = tr!(
                            cx,
                            renter_added_by,
                            name: name_of(cx, &names, &doc.doc.created_by),
                            date: date_label(cx, doc.doc.created_at.date_naive()),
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
                                            aria-label=(t!(document_delete))
                                            title=(t!(document_delete))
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
                                        let file_title = tr!(cx, file_of, title: title.as_str());
                                        let is_pdf = f.content_type == "application/pdf";
                                        let size = size_label(f.size_bytes);
                                        <div class="group relative">
                                            <a
                                                href=(&url)
                                                target="_blank"
                                                rel="noopener"
                                                class="block overflow-hidden rounded-md border bg-muted"
                                                title=(t!(file_open, size: size.as_str()))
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
                                                    aria-label=(t!(file_remove))
                                                    title=(t!(file_remove))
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
                                                    &l_add_file
                                                } else {
                                                    &l_add_page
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
            <h3 class="text-sm font-semibold">(t!(audit_entity, entity: "stay"))</h3>
            if detail.stays.is_empty() {
                <p
                    class="rounded-lg border border-dashed px-3 py-4 text-center text-sm text-muted-foreground"
                >
                    (t!(renter_no_stays))
                </p>
            } else {
                <ul class="flex flex-col divide-y rounded-lg border">
                    #[key(stay.id)]
                    for stay in &detail.stays {
                        let code = stay.room_code.clone();
                        let period = period_text(cx, stay.start_date, stay.end_date);
                        let rent_now = effective_stay_rent(
                            stay,
                            &detail.rent_changes,
                            &month_now,
                        );
                        let rent = tr!(cx, rent_per_month, amount: inr(rent_now.into()));
                        let billing = billing_label(cx, stay);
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
                                title=(t!(renter_open_room))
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
            <h3 class="text-sm font-semibold">(t!(activity_recent))</h3>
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
                    (t!(renter_danger))
                </h3>
                if can_delete {
                    <p class="text-sm text-muted-foreground">
                        (t!(renter_danger.text))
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
                        (t!(renter_delete))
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
                        (t!(renter_delete))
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
        title: view! { (t!(renter_edit)) },
        description: view! { (t!(renter_edit.text)) },
        submit_text: &l_save,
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
                ok l_renter_updated;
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
                        <span class="text-sm font-medium">(t!(renter_photo))</span>
                        upload_button(
                            url: &upload_photo,
                            mode: "photo",
                            title: &photo_title,
                            text: &photo_text,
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
            title: view! { (t!(phone_add.title)) },
            description: view! { (t!(phone_add.text)) },
            submit_text: &l_add,
            glyph: Some(iconify_icon!("lucide:check")),
            submit: attributes! {
                @click=(submit!(
                    (pa_open, p_saving, toast, version)
                    add_phone_proc(id, p_phone.get(), p_label.get(), p_primary.get());
                    ok l_phone_added;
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
            title: view! { (t!(phone_edit.title)) },
            description: view! { (t!(phone_edit.text)) },
            submit_text: &l_save,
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
                    ok l_phone_updated;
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
            title: view! { (t!(phone_remove.title)) },
            description: view! {
                <span class="font-medium text-foreground">$(pd_title.get())</span>
                (t!(phone_remove.text))
            },
            submit_text: &l_remove,
            glyph: Some(iconify_icon!("lucide:trash-2")),
            submit: attributes! {
                @click=(submit!(
                    (pd_open, pd_saving, toast, version)
                    delete_phone_proc(pd_id.get());
                    ok l_phone_removed;
                    failed l_remove_failed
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
        title: view! { (t!(adjustment_add)) },
        description: view! { (t!(adjustment_add.text)) },
        submit_text: &l_add,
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
                ok l_adjustment_added;
                error j_error
            ))
        },
        <div class="flex flex-col gap-4">
            select_field(
                id: "adjustment-kind",
                title: &l_kind,
                value: &j_kind,
                options: &adjustment_kinds
            )
            <div class="grid grid-cols-2 gap-3">
                text_field(
                    id: "adjustment-month",
                    title: &l_month,
                    value: &j_month,
                    kind: Some("month"),
                    placeholder: Some("YYYY-MM"),
                    required: true
                )
                money_field(
                    id: "adjustment-amount",
                    title: &l_amount,
                    value: &j_amount,
                    required: true,
                    signed: true
                )
            </div>
            <p class="text-xs text-muted-foreground">
                <span :hidden=$(j_kind.get() != "override")>
                    (t!(adjustment_hint, kind: "override"))
                </span>
                <span :hidden=$(j_kind.get() == "override")>
                    (t!(adjustment_hint, kind: "adjustment"))
                </span>
            </p>
            text_field(
                id: "adjustment-reason",
                title: &l_reason,
                value: &j_reason,
                placeholder: Some(l_reason_example.as_str())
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
            title: view! { (t!(adjustment_delete.title)) },
            description: view! {
                <span class="font-medium text-foreground">$(jd_title.get())</span>
                (t!(adjustment_delete.text))
            },
            submit_text: &l_delete,
            glyph: Some(iconify_icon!("lucide:trash-2")),
            submit: attributes! {
                @click=(submit!(
                    (jd_open, jd_saving, toast, version)
                    delete_adjustment_proc(jd_id.get());
                    ok l_adjustment_deleted;
                    failed l_delete_failed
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
        title: view! { (t!(document_add.title)) },
        description: view! { (t!(document_add.text)) },
        submit_text: &l_add,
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
                ok l_document_added;
                error doc_error
            ))
        },
        <div class="flex flex-col gap-4">
            select_field(
                id: "document-type",
                title: &l_type,
                value: &doc_type,
                options: &doc_types
            )
            <div :hidden=$(doc_type.get() != "other")>
                text_field(
                    id: "document-label",
                    title: &l_document_name,
                    value: &doc_label,
                    required: true,
                    placeholder: Some(l_document_example.as_str())
                )
            </div>
            text_field(
                id: "document-number",
                title: &l_number,
                value: &doc_number,
                placeholder: Some(l_number_hint.as_str())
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
            title: view! { (t!(document_delete.title)) },
            description: view! {
                <span class="font-medium text-foreground">$(dd_title.get())</span>
                (t!(document_delete.text))
            },
            submit_text: &l_delete,
            glyph: Some(iconify_icon!("lucide:trash-2")),
            submit: attributes! {
                @click=(submit!(
                    (dd_open, dd_saving, toast, version)
                    delete_document_proc(dd_id.get());
                    ok l_document_deleted;
                    failed l_delete_failed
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
            title: view! { (t!(file_remove.title)) },
            description: view! {
                (t!(file_remove.before))
                <span class="font-medium text-foreground">$(df_title.get())</span>
                (t!(file_remove.after))
            },
            submit_text: &l_remove,
            glyph: Some(iconify_icon!("lucide:trash-2")),
            submit: attributes! {
                @click=(submit!(
                    (df_open, df_saving, toast, version)
                    delete_file_proc(df_id.get());
                    ok l_file_removed;
                    failed l_remove_failed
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
            title: view! { (t!(renter_delete.title, name: renter.name.as_str())) },
            description: view! { (t!(renter_delete.text)) },
            submit_text: &l_delete,
            glyph: Some(iconify_icon!("lucide:trash-2")),
            submit: attributes! {
                @click=(submit!(
                    (x_open, x_saving, toast, version)
                    delete_renter_proc(id);
                    ok l_renter_deleted;
                    failed l_delete_failed;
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

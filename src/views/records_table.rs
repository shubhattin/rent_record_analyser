//! Records tab: every payment in a table, newest first, with type and approval
//! filters and "Load more". Admins get a per-row menu: approve (pending rows; alert
//! dialog), edit (dialog with a confirmation step; Save only enabled after a
//! change) and delete (alert dialog). Adders get Edit on rent rows linked to a
//! renter; editing an approved row sends it back for approval (the dialog warns).
//!
//! The table is a shard: the filters, the row limit and `version` are signals it
//! reads on the server, so changing any of them re-renders it there.

use std::collections::HashMap;

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, procedure, shard, signal},
  view::{View, attributes, element_id, view},
};

use crate::components::badge::{BadgeVariant, badge};
use crate::components::button::{ButtonSize, ButtonVariant, button, button_variants};
use crate::components::dialog::{dialog_description, dialog_title};
use crate::components::dropdown_menu::{
  dropdown_menu, dropdown_menu_content, dropdown_menu_item, dropdown_menu_trigger,
};
use crate::components::empty::empty;
use crate::components::floating::FloatingAlign;
use crate::components::form_dialog::{Tone, form_dialog, submit};
use crate::components::segments::{SEGMENT, SEGMENTS};
use crate::components::table::{
  table, table_body, table_cell, table_head, table_header, table_row,
};
use crate::components::toast::Toast;
use crate::entities::rent_data::RentType;
use crate::features::audit::Actor;
use crate::features::auth::{require_access, require_adder, require_admin, user_names};
use crate::features::records::{
  self, MONTH_NAMES, RecordInput, Status, date_label, inr, month_label,
};
use crate::state::AppState;
use crate::views::add_record::{BARE_VALUE, record_dialog, renter_choices};
use crate::views::overview::PENDING_MARK;

/// Rows shown at first, and added by each "Load more".
const PAGE: usize = 25;
/// Upper bound for the client-controlled limit.
const LIMIT_MAX: usize = 5000;

const FILTERS: [(&str, &str); 3] = [
  ("all", "All"),
  ("rent", "Rent"),
  ("electricity", "Electricity"),
];

const STATUS_FILTERS: [(&str, &str); 3] = [
  ("all", "All"),
  ("approved", "Approved"),
  ("pending", "Pending"),
];

// ---------------------------------------------------------------------------
// Procedures (each has its own endpoint: always re-check access)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
#[procedure]
async fn update_record(
  cx: &Cx,
  id: i32,
  rent_type: String,
  date: String,
  month: String,
  amount: String,
  renter_id: String,
  notes: String,
) -> Result<std::result::Result<String, String>> {
  let viewer = require_adder(cx).await?;
  let is_admin = viewer.access.is_admin();
  let state = context::<AppState>(cx);
  let input = RecordInput {
    rent_type,
    date,
    month,
    amount,
    renter_id,
    notes,
  };
  let actor = Actor::from_viewer(viewer);
  Ok(records::update(&state.db, id, actor, is_admin, &input).await)
}

#[procedure]
async fn delete_record(cx: &Cx, id: i32) -> Result<std::result::Result<String, String>> {
  let viewer = require_admin(cx).await?;
  let state = context::<AppState>(cx);
  Ok(records::delete(&state.db, id, Actor::from_viewer(viewer)).await)
}

#[procedure]
async fn approve_record(cx: &Cx, id: i32) -> Result<std::result::Result<String, String>> {
  let viewer = require_admin(cx).await?;
  let state = context::<AppState>(cx);
  Ok(records::approve(&state.db, id, Actor::from_viewer(viewer)).await)
}

// ---------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------

/// `Feb 2026`.
fn short_month(month: &str) -> String {
  match records::parse_month(month) {
    Some((year, m)) => format!("{} {year}", &MONTH_NAMES[m as usize - 1][..3]),
    None => month.to_owned(),
  }
}

#[shard]
pub async fn records_panel(
  cx: &Cx,
  version: Signal<usize>,
  toast: Signal<Toast>,
) -> Result<impl View> {
  let viewer = require_access(cx).await?;
  let is_admin = viewer.access.is_admin();
  let can_edit = viewer.access.can_add();
  let _ = version.get();
  let limit = signal(cx, || PAGE);
  let filter = signal(cx, || "all".to_owned());
  let status = signal(cx, || "all".to_owned());
  let shown = limit.get().clamp(1, LIMIT_MAX);
  let kind = RentType::parse(&filter.get());
  let db = &context::<AppState>(cx).db;
  let loaded = records::latest(db, shown as u64, kind, Status::parse(&status.get())).await;
  let (rows, total) = match &loaded {
    Ok((rows, total)) => (rows.clone(), *total),
    Err(_) => (Vec::new(), 0),
  };
  let error = loaded.err().map(|e| {
    eprintln!("loading records failed: {e}");
    "Database error, try again.".to_owned()
  });
  let ids: Vec<&str> = rows.iter().map(|r| r.user_id.as_str()).collect();
  let names = user_names(cx, &ids).await;
  let renter_names = records::renter_names(db, rows.iter().filter_map(|r| r.renter_id))
    .await
    .unwrap_or_else(|e| {
      eprintln!("loading renter names failed: {e}");
      HashMap::new()
    });
  // Only the edit dialog needs these.
  let renters = if can_edit {
    records::renter_options(db).await.unwrap_or_else(|e| {
      eprintln!("loading renters failed: {e}");
      Vec::new()
    })
  } else {
    Vec::new()
  };
  let renters = renter_choices(&renters);
  let remaining = (total as usize).saturating_sub(rows.len());

  // Edit dialog: current values and the originals they are compared with.
  let edit_open = signal(cx, || false);
  let edit_confirming = signal(cx, || false);
  let edit_saving = signal(cx, || false);
  let edit_error = signal(cx, String::new);
  let e_id = signal(cx, || 0i32);
  let e_kind = signal(cx, || "rent".to_owned());
  let e_date = signal(cx, String::new);
  let e_month = signal(cx, String::new);
  let e_amount = signal(cx, String::new);
  let e_renter_id = signal(cx, String::new);
  let e_renter_search = signal(cx, String::new);
  let e_notes = signal(cx, String::new);
  let e_added_by = signal(cx, String::new);
  let e_pending = signal(cx, || false);
  let o_kind = signal(cx, String::new);
  let o_date = signal(cx, String::new);
  let o_month = signal(cx, String::new);
  let o_amount = signal(cx, String::new);
  let o_renter_id = signal(cx, String::new);
  let o_notes = signal(cx, String::new);

  // Delete confirmation.
  let delete_open = signal(cx, || false);
  let deleting = signal(cx, || false);
  let d_id = signal(cx, || 0i32);
  let d_summary = signal(cx, String::new);
  let d_added_by = signal(cx, String::new);

  // Approve confirmation.
  let approve_open = signal(cx, || false);
  let approving = signal(cx, || false);
  let a_id = signal(cx, || 0i32);
  let a_summary = signal(cx, String::new);
  let a_added_by = signal(cx, String::new);

  Ok(view! {
    <div class="flex flex-col gap-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
            for (label, options, value) in [
                ("Filter by type", FILTERS, &filter),
                ("Filter by approval", STATUS_FILTERS, &status),
            ] {
                <div class=(SEGMENTS) role="group" aria-label=(label)>
                    for (option, text) in options {
                        <button
                            type="button"
                            class=(SEGMENT)
                            :aria-pressed=$(if value.get() == option {
                                "true"
                            } else {
                                "false"
                            })
                            @click=$(|_e: Event| {
                                value.set(option.to_owned());
                                limit.set(PAGE);
                            })
                        >
                            (text)
                        </button>
                    }
                </div>
            }
            <p class="text-xs text-muted-foreground">
                (rows.len())
                " of "
                (total)
                " records"
            </p>
        </div>

        <div class="overflow-hidden rounded-xl border bg-card shadow-xs">
            if let Some(error) = &error {
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: "Couldn't load records",
                    description: Some(error.as_str())
                )
            } else if rows.is_empty() {
                empty(
                    icon_data: iconify_icon!("lucide:inbox"),
                    title: "No records",
                    description: Some("Nothing matches this filter yet.")
                )
            } else {
                <div class="overflow-x-auto">
                    table(
                        table_header(
                            attrs: attributes! { class="bg-muted/40" },
                            table_row(
                                table_head("Paid on")
                                table_head(
                                    attrs: attributes! { class="max-sm:hidden" },
                                    "For month"
                                )
                                table_head("Type")
                                table_head("Renter")
                                table_head(
                                    attrs: attributes! { class="text-right" },
                                    "Amount"
                                )
                                table_head(
                                    attrs: attributes! { class="max-sm:hidden" },
                                    "Added by"
                                )
                                if can_edit {
                                    table_head(
                                        attrs: attributes! { class="w-12" },
                                        <span class="sr-only">"Actions"</span>
                                    )
                                }
                            )
                        )
                        table_body(
                            #[key(row.id)]
                            for row in &rows {
                                let id = row.id;
                                let kind_s = row.rent_type.slug().to_owned();
                                let date_s = row.date.format("%Y-%m-%d").to_string();
                                let month_s = row.month.clone();
                                let amount_s = row.amount.to_string();
                                let renter_id_s = match (row.rent_type, row.renter_id) {
                                    (_, Some(id)) => id.to_string(),
                                    (RentType::Rent, None) => BARE_VALUE.to_owned(),
                                    (RentType::Electricity, None) => String::new(),
                                };
                                let notes_s = row.notes.clone().unwrap_or_default();
                                let renter = row.renter_id.map(
                                    |id| {
                                        renter_names.get(&id).map_or("Unknown", String::as_str)
                                    },
                                );
                                let summary = format!(
                                    "{} {}{} for {}, paid on {}",
                                    inr(row.amount.into()),
                                    if row.rent_type == RentType::Rent {
                                        "rent"
                                    } else {
                                        "electricity"
                                    },
                                    renter.map(|r| format!(" from {r}")).unwrap_or_default(),
                                    month_label(&row.month),
                                    date_label(row.date),
                                );
                                let added_by = names
                                    .get(&row.user_id)
                                    .cloned()
                                    .unwrap_or_else(|| "Unknown".to_owned());
                                let added_by_first = added_by
                                    .split_whitespace()
                                    .next()
                                    .unwrap_or("Unknown")
                                    .to_owned();
                                let pending = row.pending;
                                // Unlinked payments are admin only, like electricity.
                                let editable = if is_admin {
                                    true
                                } else {
                                    row.rent_type == RentType::Rent && row.renter_id.is_some()
                                };
                                let menu = element_id(cx);
                                table_row(
                                    table_cell(
                                        attrs: attributes! { class="whitespace-nowrap tabular-nums" },
                                        <div class="flex flex-col">
                                            (date_label(row.date))
                                            <span class="text-xs text-muted-foreground sm:hidden">
                                                "for "
                                                (short_month(&row.month))
                                            </span>
                                        </div>
                                    )
                                    table_cell(
                                        attrs: attributes! {
                                            class="whitespace-nowrap text-muted-foreground max-sm:hidden"
                                        },
                                        (short_month(&row.month))
                                    )
                                    table_cell(
                                        <div class="flex items-center gap-1.5">
                                            if row.rent_type == RentType::Rent {
                                                badge(
                                                    variant: BadgeVariant::Outline,
                                                    attrs: attributes! {
                                                        class="gap-1 border-sky-500/30 bg-sky-500/10 text-sky-700 dark:text-sky-300"
                                                    },
                                                    icon(
                                                        data: iconify_icon!("lucide:house"),
                                                        attrs: attributes! { class="size-3" }
                                                    )
                                                    "Rent"
                                                )
                                            } else {
                                                badge(
                                                    variant: BadgeVariant::Outline,
                                                    attrs: attributes! {
                                                        class="gap-1 border-amber-500/30 bg-amber-500/10 text-amber-700 dark:text-amber-300"
                                                    },
                                                    icon(
                                                        data: iconify_icon!("lucide:zap"),
                                                        attrs: attributes! { class="size-3" }
                                                    )
                                                    "Electricity"
                                                )
                                            }
                                        </div>
                                    )
                                    table_cell(
                                        <div class="flex max-w-32 flex-col sm:max-w-56">
                                            if let (Some(rid), Some(renter)) = (row.renter_id, renter) {
                                                <a
                                                    href=(format!("/rooms?view=renters&renter={rid}"))
                                                    class="truncate font-medium underline-offset-4 hover:underline"
                                                    title="Open renter profile"
                                                >
                                                    (renter)
                                                </a>
                                            } else if row.rent_type == RentType::Rent {
                                                <span
                                                    class="text-muted-foreground"
                                                    title="Not linked to a renter"
                                                >
                                                    "—"
                                                </span>
                                            }
                                            if let Some(notes) = &row.notes {
                                                <span
                                                    class="truncate text-xs text-muted-foreground"
                                                    title=(notes)
                                                >
                                                    (notes)
                                                </span>
                                            }
                                        </div>
                                    )
                                    table_cell(
                                        attrs: attributes! {
                                            class="text-right font-medium whitespace-nowrap tabular-nums"
                                        },
                                        if row.rent_type == RentType::Electricity {
                                            <span class="text-amber-700 dark:text-amber-300">
                                                "−"
                                                (inr(row.amount.into()))
                                            </span>
                                        } else if row.pending {
                                            <span class=(PENDING_MARK) title="Awaiting approval">
                                                (inr(row.amount.into()))
                                            </span>
                                        } else {
                                            (inr(row.amount.into()))
                                        }
                                    )
                                    table_cell(
                                        attrs: attributes! { class="max-sm:hidden text-muted-foreground" },
                                        (&added_by)
                                    )
                                    if can_edit {
                                        table_cell(
                                            attrs: attributes! { class="text-right" },
                                            if editable {
                                                dropdown_menu(
                                                    dropdown_menu_trigger(
                                                        target: &menu,
                                                        attrs: attributes! {
                                                            aria-label="Record actions"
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
                                                        if is_admin && row.pending {
                                                            dropdown_menu_item(
                                                                close: Some(&menu),
                                                                attrs: attributes! {
                                                                    class="text-emerald-700 dark:text-emerald-400"
                                                                    @click=$(|_e: Event| {
                                                                        a_id.set(id);
                                                                        a_summary.set(summary.clone());
                                                                        a_added_by.set(added_by_first.clone());
                                                                        approve_open.set(true);
                                                                    })
                                                                },
                                                                icon(data: iconify_icon!("lucide:badge-check"))
                                                                "Approve"
                                                            )
                                                        }
                                                        dropdown_menu_item(
                                                            close: Some(&menu),
                                                            attrs: attributes! {
                                                                @click=$(|_e: Event| {
                                                                    e_id.set(id);
                                                                    e_kind.set(kind_s.clone());
                                                                    e_date.set(date_s.clone());
                                                                    e_month.set(month_s.clone());
                                                                    e_amount.set(amount_s.clone());
                                                                    e_renter_id.set(renter_id_s.clone());
                                                                    e_renter_search.set("".to_owned());
                                                                    e_notes.set(notes_s.clone());
                                                                    e_added_by.set(added_by.clone());
                                                                    e_pending.set(pending);
                                                                    o_kind.set(kind_s.clone());
                                                                    o_date.set(date_s.clone());
                                                                    o_month.set(month_s.clone());
                                                                    o_amount.set(amount_s.clone());
                                                                    o_renter_id.set(renter_id_s.clone());
                                                                    o_notes.set(notes_s.clone());
                                                                    edit_error.set("".to_owned());
                                                                    edit_confirming.set(false);
                                                                    edit_open.set(true);
                                                                })
                                                            },
                                                            icon(data: iconify_icon!("lucide:pencil"))
                                                            "Edit"
                                                        )
                                                        if is_admin {
                                                            dropdown_menu_item(
                                                                close: Some(&menu),
                                                                attrs: attributes! {
                                                                    class="text-destructive hover:bg-destructive/10"
                                                                    @click=$(|_e: Event| {
                                                                        d_id.set(id);
                                                                        d_summary.set(summary.clone());
                                                                        d_added_by.set(added_by_first.clone());
                                                                        delete_open.set(true);
                                                                    })
                                                                },
                                                                icon(data: iconify_icon!("lucide:trash-2"))
                                                                "Delete"
                                                            )
                                                        }
                                                    )
                                                )
                                            }
                                        )
                                    }
                                )
                            }
                        )
                    )
                </div>
            }
        </div>

        if remaining > 0 {
            <div class="flex justify-center">
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        @click=$(|_e: Event| limit.set(limit.get() + PAGE))
                    },
                    icon(
                        data: iconify_icon!("lucide:chevrons-down"),
                        attrs: attributes! { class="size-4" }
                    )
                    "Load "
                    (PAGE.min(remaining))
                    " more"
                )
            </div>
        }
    </div>

    // ---------------- Edit ----------------
    // Borrowed: the nested `view!`s would move them.
    let (edit_confirming, e_added_by) = (&edit_confirming, &e_added_by);
    let (a_summary, a_added_by) = (&a_summary, &a_added_by);
    let (d_summary, d_added_by) = (&d_summary, &d_added_by);
    record_dialog(
        prefix: "edit",
        open: &edit_open,
        saving: &edit_saving,
        error: &edit_error,
        confirming: &edit_confirming,
        kind: &e_kind,
        date: &e_date,
        month: &e_month,
        amount: &e_amount,
        renter_id: &e_renter_id,
        renter_search: &e_renter_search,
        notes: &e_notes,
        renters: &renters,
        allow_bare: is_admin,
        show_kind: is_admin,
        header: view! {
            dialog_title(
                attrs: attributes! { id="edit-record-dialog-title" },
                <span :hidden=$(edit_confirming.get())>"Edit record"</span>
                <span :hidden=$(!edit_confirming.get())>"Save these changes?"</span>
            )
            dialog_description(
                "Added by "
                <span class="font-medium text-foreground">$(e_added_by.get())</span>
            )
        },
        next: view! {
            icon(
                data: iconify_icon!("lucide:save"),
                attrs: attributes! { class="size-4" }
            )
            "Save"
        },
        next_attrs: attributes! {
            :disabled=$(if e_amount.get().trim() != o_amount.get().trim() {
                false
            } else if e_date.get() != o_date.get() {
                false
            } else if e_month.get() != o_month.get() {
                false
            } else if e_kind.get() != o_kind.get() {
                false
            } else if e_renter_id.get() != o_renter_id.get() {
                false
            } else if e_notes.get().trim() != o_notes.get().trim() {
                false
            } else {
                true
            })
        },
        confirm_text: "Confirm",
        submit: attributes! {
            @click=(submit!(
                  (edit_open, edit_saving, toast, version)
                  update_record(
                      e_id.get(),
                      e_kind.get(),
                      e_date.get(),
                      e_month.get(),
                      e_amount.get(),
                      if e_renter_id.get() == BARE_VALUE {
                          "".to_owned()
                      } else {
                          e_renter_id.get()
                      },
                      e_notes.get()
                  );
                  ok "Record updated";
                  error edit_error;
                  always { edit_confirming.set(false); }
              ))
        },
        if !is_admin {
            <p
                class="flex items-start gap-2 rounded-lg border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-sm text-amber-800 dark:text-amber-300"
                role="note"
                :hidden=$(e_pending.get())
            >
                icon(
                    data: iconify_icon!("lucide:triangle-alert"),
                    attrs: attributes! { class="mt-0.5 size-4 shrink-0" }
                )
                <span>
                    "This payment is approved. Saving a change moves it back to "
                    <span class="font-medium">"awaiting approval"</span>
                    " until an admin approves it again."
                </span>
            </p>
        }
    )

    // ---------------- Approve ----------------
    form_dialog(
        id: "approve-record-dialog",
        open: &approve_open,
        saving: &approving,
        alert: true,
        tone: Tone::Success,
        badge: Some(iconify_icon!("lucide:badge-check")),
        title: view! { "Approve this payment?" },
        description: view! {
            <span class="font-medium text-foreground">$(a_summary.get())</span>
            ", added by "
            <span class="font-medium text-foreground">$(a_added_by.get())</span>
            "."
        },
        submit_text: "Approve",
        glyph: Some(iconify_icon!("lucide:check")),
        submit: attributes! {
            @click=(submit!(
                  (approve_open, approving, toast, version)
                  approve_record(a_id.get());
                  ok "Record approved";
                  failed "Could not approve"
              ))
        }
    )

    // ---------------- Delete ----------------
    form_dialog(
        id: "delete-record-dialog",
        open: &delete_open,
        saving: &deleting,
        alert: true,
        tone: Tone::Danger,
        badge: Some(iconify_icon!("lucide:triangle-alert")),
        title: view! { "Delete this payment?" },
        description: view! {
            <span class="font-medium text-foreground">$(d_summary.get())</span>
            ", added by "
            <span class="font-medium text-foreground">$(d_added_by.get())</span>
            ". This cannot be undone."
        },
        submit_text: "Delete",
        glyph: Some(iconify_icon!("lucide:trash-2")),
        submit: attributes! {
            @click=(submit!(
                  (delete_open, deleting, toast, version)
                  delete_record(d_id.get());
                  ok "Record deleted";
                  failed "Could not delete"
              ))
        }
    )
})
}

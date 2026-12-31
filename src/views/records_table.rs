//! Records tab: every payment in a table, newest first, with type and approval
//! filters and "Load more". Admins get a per-row menu: approve (pending rows; alert
//! dialog that compares an edit with the approved values and has a small "Reject"
//! link to a second warning dialog), edit (dialog with a confirmation step; Save
//! only enabled after a change) and delete (alert dialog). Adders get Edit on rent
//! rows linked to a renter that they added themselves; editing an approved row
//! sends it back for approval (the dialog warns).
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
use crate::features::lang::{date_label, short_month_label, shown};
use crate::features::records::{self, RecordInput, Status, inr, parse_month};
use crate::state::AppState;
use crate::views::add_record::{BARE_VALUE, record_dialog, renter_choices};
use crate::views::overview::PENDING_MARK;
use crate::{t, tr};

/// Rows shown at first, and added by each "Load more".
const PAGE: usize = 25;
/// Upper bound for the client-controlled limit.
const LIMIT_MAX: usize = 5000;

/// Type filter values (`records_filter` variants).
const FILTERS: [&str; 3] = ["all", "rent", "electricity"];

/// Approval filter values (`records_status` variants).
const STATUS_FILTERS: [&str; 3] = ["all", "approved", "pending"];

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
  Ok(shown(
    cx,
    records::update(&state.db, id, actor, is_admin, &input).await,
  ))
}

#[procedure]
async fn delete_record(cx: &Cx, id: i32) -> Result<std::result::Result<String, String>> {
  let viewer = require_admin(cx).await?;
  let state = context::<AppState>(cx);
  Ok(shown(
    cx,
    records::delete(&state.db, id, Actor::from_viewer(viewer)).await,
  ))
}

/// `confirmed` is the dialog's "I understand" box.
#[procedure]
async fn reject_record(
  cx: &Cx,
  id: i32,
  seen: String,
  confirmed: bool,
) -> Result<std::result::Result<String, String>> {
  let viewer = require_admin(cx).await?;
  if !confirmed {
    return Ok(Err(tr!(cx, records_tick_to_confirm)));
  }
  let state = context::<AppState>(cx);
  Ok(shown(
    cx,
    records::reject(&state.db, id, &seen, Actor::from_viewer(viewer)).await,
  ))
}

/// `seen` is the record's stamp when the dialog was opened.
#[procedure]
async fn approve_record(
  cx: &Cx,
  id: i32,
  seen: String,
) -> Result<std::result::Result<String, String>> {
  let viewer = require_admin(cx).await?;
  let state = context::<AppState>(cx);
  Ok(shown(
    cx,
    records::approve(&state.db, id, &seen, Actor::from_viewer(viewer)).await,
  ))
}

// ---------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------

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
    tr!(cx, common_db_error)
  });
  let requesters = rows
    .iter()
    .filter_map(|r| r.review.as_ref()?.requested_by.as_deref());
  let ids: Vec<&str> = rows
    .iter()
    .map(|r| r.user_id.as_str())
    .chain(requesters)
    .collect();
  let names = user_names(cx, &ids).await;
  let earlier_renters = rows
    .iter()
    .filter_map(|r| r.review.as_ref()?.previous.as_ref()?.renter_id);
  let renter_ids = rows
    .iter()
    .filter_map(|r| r.renter_id)
    .chain(earlier_renters);
  let renter_names = records::renter_names(db, renter_ids)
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
  let renters = renter_choices(cx, &renters);
  let remaining = (total as usize).saturating_sub(rows.len());
  let unknown = tr!(cx, common_unknown);
  let load_failed = tr!(cx, overview_load_failed);
  let no_records = tr!(cx, records_empty);
  let no_match = tr!(cx, records_empty_filter);
  let saved = tr!(cx, records_updated);
  let approved = tr!(cx, records_approved);
  let approve_failed = tr!(cx, records_approve_failed);
  let rejected = tr!(cx, records_rejected);
  let reject_failed = tr!(cx, records_reject_failed);
  let deleted = tr!(cx, records_deleted);
  let delete_failed = tr!(cx, common_delete_failed);
  let approve_text = tr!(cx, common_approve);
  let reject_text = tr!(cx, common_reject);
  let delete_text = tr!(cx, common_delete);
  let confirm_text = tr!(cx, common_confirm);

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
  // An adder's edit of an approved payment: what changed, both ways.
  let a_edit = signal(cx, || false);
  let a_changes = signal(cx, String::new);
  let a_restore = signal(cx, String::new);
  let a_stamp = signal(cx, String::new);
  let a_rejectable = signal(cx, || false);

  // Reject (opened from the approve dialog).
  let reject_open = signal(cx, || false);
  let rejecting = signal(cx, || false);
  let r_ack = signal(cx, || false);

  Ok(view! {
    <div class="flex flex-col gap-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
            for (group, options, value) in [
                ("type", FILTERS, &filter),
                ("approval", STATUS_FILTERS, &status),
            ] {
                <div
                    class=(SEGMENTS)
                    role="group"
                    aria-label=(t!(records_filter_label, group))
                >
                    for option in options {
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
                            if group == "type" {
                                (t!(records_filter, filter: option))
                            } else {
                                (t!(records_status, status: option))
                            }
                        </button>
                    }
                </div>
            }
            <p class="text-xs text-muted-foreground">
                (t!(records_shown, shown: rows.len(), total))
            </p>
        </div>

        <div class="overflow-hidden rounded-xl border bg-card shadow-xs">
            if let Some(error) = &error {
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: &load_failed,
                    description: Some(error.as_str())
                )
            } else if rows.is_empty() {
                empty(
                    icon_data: iconify_icon!("lucide:inbox"),
                    title: &no_records,
                    description: Some(no_match.as_str())
                )
            } else {
                <div class="overflow-x-auto">
                    table(
                        table_header(
                            attrs: attributes! { class="bg-muted/40" },
                            table_row(
                                table_head((t!(record_field, field: "date")))
                                table_head(
                                    attrs: attributes! { class="max-sm:hidden" },
                                    (t!(record_field, field: "month"))
                                )
                                table_head((t!(record_field, field: "type")))
                                table_head((t!(record_field, field: "renter")))
                                table_head(
                                    attrs: attributes! { class="text-right" },
                                    (t!(record_field, field: "amount"))
                                )
                                table_head(
                                    attrs: attributes! { class="max-sm:hidden" },
                                    (t!(records_added_by_head))
                                )
                                if can_edit {
                                    table_head(
                                        attrs: attributes! { class="w-12" },
                                        <span class="sr-only">(t!(records_actions))</span>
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
                                        renter_names
                                            .get(&id)
                                            .map_or(unknown.as_str(), String::as_str)
                                    },
                                );
                                let (year, month_number) = parse_month(&row.month).unwrap_or(
                                    (0, 1),
                                );
                                let summary = tr!(
                                          cx,
                                          records_row_summary,
                                          amount: inr(row.amount.into()),
                                          kind: row.rent_type.slug(),
                                          has_renter: if renter.is_some() { "yes" } else { "no" },
                                          renter: renter.unwrap_or_default(),
                                          month: month_number,
                                          year: year.to_string(),
                                          date: date_label(cx, row.date),
                                      );
                                let added_by = names
                                    .get(&row.user_id)
                                    .cloned()
                                    .unwrap_or_else(|| unknown.clone());
                                let added_by_first = added_by
                                    .split_whitespace()
                                    .next()
                                    .unwrap_or(&unknown)
                                    .to_owned();
                                let pending = row.pending;
                                // Who sent it for review: the adder who added or edited it.
                                let requester = row
                                    .review
                                    .as_ref()
                                    .and_then(|r| r.requested_by.as_ref())
                                    .and_then(|id| names.get(id))
                                    .and_then(|n| n.split_whitespace().next())
                                    .map_or_else(|| added_by_first.clone(), str::to_owned);
                                let previous = row
                                    .review
                                    .as_ref()
                                    .filter(|r| r.edit)
                                    .and_then(|r| r.previous.as_ref());
                                let edited = previous.is_some();
                                let changes = previous
                                    .map(
                                        |p| {
                                            records::review_changes(
                                                cx,
                                                p,
                                                row,
                                                p
                                                    .renter_id
                                                    .and_then(|id| renter_names.get(&id))
                                                    .map(String::as_str),
                                                renter,
                                            )
                                        },
                                    )
                                    .unwrap_or_default();
                                let changes_text = changes
                                    .iter()
                                    .map(
                                        |c| format!("{}: {} → {}", c.field, c.before, c.after),
                                    )
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                // Changed and then changed back: still awaits approval.
                                let changes_text = if changes.is_empty() {
                                    tr!(cx, records_no_difference)
                                } else {
                                    changes_text
                                };
                                let restore_text = changes
                                    .iter()
                                    .map(
                                        |c| format!("{}: {} → {}", c.field, c.after, c.before),
                                    )
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                let restore_text = if changes.is_empty() {
                                    tr!(cx, records_nothing_restored)
                                } else {
                                    restore_text
                                };
                                let stamp = row.stamp.clone();
                                let rejectable = row
                                    .review
                                    .as_ref()
                                    .is_some_and(|r| r.rejectable);
                                let amount_before = changes
                                    .iter()
                                    .find(|c| c.key == "amount")
                                    .map(|c| c.before.clone());
                                // Unlinked payments are admin only, like electricity; adders
                                // edit only what they added.
                                let editable = if is_admin {
                                    true
                                } else if row.user_id != viewer.user.id {
                                    false
                                } else {
                                    row.rent_type == RentType::Rent && row.renter_id.is_some()
                                };
                                let menu = element_id(cx);
                                table_row(
                                    table_cell(
                                        attrs: attributes! { class="whitespace-nowrap tabular-nums" },
                                        <div class="flex flex-col">
                                            (date_label(cx, row.date))
                                            <span class="text-xs text-muted-foreground sm:hidden">
                                                (t!(
                                                    records_for_month,
                                                    month: short_month_label(cx, &row.month),
                                                ))
                                            </span>
                                        </div>
                                    )
                                    table_cell(
                                        attrs: attributes! {
                                            class="whitespace-nowrap text-muted-foreground max-sm:hidden"
                                        },
                                        (short_month_label(cx, &row.month))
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
                                                    (t!(common_rent))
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
                                                    (t!(common_electricity))
                                                )
                                            }
                                            if edited {
                                                badge(
                                                    variant: BadgeVariant::Outline,
                                                    attrs: attributes! {
                                                        class="gap-1 border-violet-500/30 bg-violet-500/10 text-violet-700 dark:text-violet-300"
                                                        title=(t!(records_edited.title))
                                                    },
                                                    icon(
                                                        data: iconify_icon!("lucide:pencil-line"),
                                                        attrs: attributes! { class="size-3" }
                                                    )
                                                    (t!(records_edited))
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
                                                    title=(t!(records_open_renter))
                                                >
                                                    (renter)
                                                </a>
                                            } else if row.rent_type == RentType::Rent {
                                                <span
                                                    class="text-muted-foreground"
                                                    title=(t!(records_unlinked))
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
                                            <div class="flex flex-col items-end">
                                                <span
                                                    class=(PENDING_MARK)
                                                    title=(t!(common_awaiting_approval))
                                                >
                                                    (inr(row.amount.into()))
                                                </span>
                                                if let Some(before) = &amount_before {
                                                    <span
                                                        class="text-xs font-normal text-muted-foreground line-through"
                                                        title=(t!(records_amount_before))
                                                    >
                                                        (before)
                                                    </span>
                                                }
                                            </div>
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
                                                            aria-label=(t!(records_row_actions))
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
                                                                        a_added_by.set(requester.clone());
                                                                        a_edit.set(edited);
                                                                        a_changes.set(changes_text.clone());
                                                                        a_restore.set(restore_text.clone());
                                                                        a_stamp.set(stamp.clone());
                                                                        a_rejectable.set(rejectable);
                                                                        approve_open.set(true);
                                                                    })
                                                                },
                                                                icon(data: iconify_icon!("lucide:badge-check"))
                                                                (t!(common_approve))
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
                                                            (t!(common_edit))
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
                                                                (t!(common_delete))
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
                    (t!(records_load_more, count: PAGE.min(remaining)))
                )
            </div>
        }
    </div>

    // ---------------- Edit ----------------
    // Borrowed: the nested `view!`s would move them.
    let (edit_confirming, e_added_by) = (&edit_confirming, &e_added_by);
    let (a_summary, a_added_by, a_edit) = (&a_summary, &a_added_by, &a_edit);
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
                <span :hidden=$(edit_confirming.get())>(t!(records_edit_title))</span>
                <span :hidden=$(!edit_confirming.get())>(t!(records_save_title))</span>
            )
            dialog_description(
                (t!(records_added_by))
                " "
                <span class="font-medium text-foreground">$(e_added_by.get())</span>
            )
        },
        next: view! {
            icon(
                data: iconify_icon!("lucide:save"),
                attrs: attributes! { class="size-4" }
            )
            (t!(common_save))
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
        confirm_text: &confirm_text,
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
                            ok saved;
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
                    (t!(records_edit_warning.before))
                    " "
                    <span class="font-medium">(t!(records_edit_warning.bold))</span>
                    " "
                    (t!(records_edit_warning.after))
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
        title: view! {
            <span :hidden=$(a_edit.get())>(t!(records_approve_title))</span>
            <span :hidden=$(!a_edit.get())>(t!(records_approve_edit_title))</span>
        },
        description: view! {
            <span class="font-medium text-foreground">$(a_summary.get())</span>
            <span :hidden=$(a_edit.get())>(t!(records_by.added))</span>
            <span :hidden=$(!a_edit.get())>(t!(records_by.edited))</span>
            <span class="font-medium text-foreground">$(a_added_by.get())</span>
            <span :hidden=$(a_edit.get())>(t!(records_by.added_end))</span>
            <span :hidden=$(!a_edit.get())>(t!(records_by.edited_end))</span>
        },
        submit_text: &approve_text,
        glyph: Some(iconify_icon!("lucide:check")),
        submit: attributes! {
            @click=(submit!(
                            (approve_open, approving, toast, version)
                            approve_record(a_id.get(), a_stamp.get());
                            ok approved;
                            failed approve_failed;
                            otherwise { version.increment(); }
                        ))
        },
        <div
            class="flex flex-col gap-1.5 rounded-lg border border-violet-500/30 bg-violet-500/5 px-3 py-2"
            :hidden=$(!a_edit.get())
        >
            <p class="text-xs font-medium text-muted-foreground">
                (t!(records_changed_since))
            </p>
            <p class="text-sm break-words whitespace-pre-line tabular-nums">
                $(a_changes.get())
            </p>
        </div>
        <div class="-mt-1 flex justify-end" :hidden=$(!a_rejectable.get())>
            <button
                type="button"
                class="inline-flex items-center gap-1 rounded text-xs text-muted-foreground underline-offset-4 hover:text-destructive hover:underline focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none"
                :disabled=$(approving.get())
                @click=$(|_e: Event| {
                    r_ack.set(false);
                    approve_open.set(false);
                    reject_open.set(true);
                })
            >
                icon(
                    data: iconify_icon!("lucide:undo-2"),
                    attrs: attributes! { class="size-3" }
                )
                (t!(records_reject_link))
            </button>
        </div>
    )

    // ---------------- Reject ----------------
    form_dialog(
        id: "reject-record-dialog",
        open: &reject_open,
        saving: &rejecting,
        alert: true,
        tone: Tone::Danger,
        badge: Some(iconify_icon!("lucide:triangle-alert")),
        title: view! {
            <span :hidden=$(a_edit.get())>(t!(records_reject_title))</span>
            <span :hidden=$(!a_edit.get())>(t!(records_reject_edit_title))</span>
        },
        description: view! {
            <span class="font-medium text-foreground">$(a_summary.get())</span>
            <span :hidden=$(a_edit.get())>(t!(records_by.added))</span>
            <span :hidden=$(!a_edit.get())>(t!(records_by.edited))</span>
            <span class="font-medium text-foreground">$(a_added_by.get())</span>
            <span :hidden=$(a_edit.get())>(t!(records_by.added_end))</span>
            <span :hidden=$(!a_edit.get())>(t!(records_by.edited_end))</span>
        },
        submit_text: &reject_text,
        glyph: Some(iconify_icon!("lucide:undo-2")),
        submit: attributes! {
            // Dimmed until the box is ticked; the procedure checks it too.
            :style=$(if r_ack.get() { "" } else { "pointer-events: none; opacity: 0.5" })
            @click=(submit!(
                            (reject_open, rejecting, toast, version)
                            reject_record(a_id.get(), a_stamp.get(), r_ack.get());
                            ok rejected;
                            failed reject_failed;
                            otherwise { version.increment(); }
                        ))
        },
        <div
            class="flex flex-col gap-2 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-sm text-destructive"
            role="note"
        >
            <p class="flex items-start gap-2" :hidden=$(a_edit.get())>
                icon(
                    data: iconify_icon!("lucide:triangle-alert"),
                    attrs: attributes! { class="mt-0.5 size-4 shrink-0" }
                )
                <span>
                    (t!(records_reject_warning.before))
                    " "
                    <span class="font-medium">(t!(records_reject_warning.bold))</span>
                    (t!(records_reject_warning.after))
                </span>
            </p>
            <p class="flex items-start gap-2" :hidden=$(!a_edit.get())>
                icon(
                    data: iconify_icon!("lucide:triangle-alert"),
                    attrs: attributes! { class="mt-0.5 size-4 shrink-0" }
                )
                <span>(t!(records_reject_edit_warning))</span>
            </p>
            <div class="flex flex-col gap-1 pl-6" :hidden=$(!a_edit.get())>
                <p class="text-xs font-medium">(t!(records_put_back))</p>
                <p class="break-words whitespace-pre-line text-foreground tabular-nums">
                    $(a_restore.get())
                </p>
            </div>
        </div>
        <label class="flex cursor-pointer items-start gap-2 text-sm">
            <input
                type="checkbox"
                class="mt-0.5 size-4 cursor-pointer accent-destructive"
                :checked=$(r_ack.get())
                @change=$(|e: Event| r_ack.set(e.target.checked))
            >
            <span>
                <span :hidden=$(a_edit.get())>(t!(records_ack_delete))</span>
                <span :hidden=$(!a_edit.get())>(t!(records_ack_undo))</span>
            </span>
        </label>
    )

    // ---------------- Delete ----------------
    form_dialog(
        id: "delete-record-dialog",
        open: &delete_open,
        saving: &deleting,
        alert: true,
        tone: Tone::Danger,
        badge: Some(iconify_icon!("lucide:triangle-alert")),
        title: view! { (t!(records_delete_title)) },
        description: view! {
            <span class="font-medium text-foreground">$(d_summary.get())</span>
            (t!(records_by.added))
            <span class="font-medium text-foreground">$(d_added_by.get())</span>
            (t!(records_by.added_end))
            (t!(common_cannot_undo))
        },
        submit_text: &delete_text,
        glyph: Some(iconify_icon!("lucide:trash-2")),
        submit: attributes! {
            @click=(submit!(
                            (delete_open, deleting, toast, version)
                            delete_record(d_id.get());
                            ok deleted;
                            failed delete_failed
                        ))
        }
    )
})
}

//! Records tab: every payment in a table, newest first, with type and approval
//! filters and "Load more". Admins get a per-row menu: approve (pending rows; alert
//! dialog), edit (dialog with a confirmation step; Save only enabled after a
//! change) and delete (alert dialog). Adders get Edit on rent rows; editing an
//! approved row sends it back for approval (the dialog warns).
//!
//! The table is a shard: the filters, the row limit and `version` are signals it
//! reads on the server, so changing any of them re-renders it there.

use chrono::Datelike;
use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, procedure, shard, signal},
  view::{View, attributes, element_id, view},
};

use crate::components::alert_dialog::alert_dialog;
use crate::components::badge::{BadgeVariant, badge};
use crate::components::button::{ButtonSize, ButtonVariant, button, button_variants};
use crate::components::dialog::{
  dialog, dialog_content, dialog_description, dialog_footer, dialog_header, dialog_title,
};
use crate::components::dropdown_menu::{
  dropdown_menu, dropdown_menu_content, dropdown_menu_item, dropdown_menu_trigger,
};
use crate::components::empty::empty;
use crate::components::floating::FloatingAlign;
use crate::components::table::{
  table, table_body, table_cell, table_head, table_header, table_row,
};
use crate::components::toast::Toast;
use crate::entities::rent_data::RentType;
use crate::features::auth::{require_access, require_adder, require_admin, user_names};
use crate::features::records::{self, MONTH_NAMES, RecordInput, Status, inr, month_label};
use crate::state::AppState;
use crate::views::add_record::{record_fields, record_summary};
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

const FILTER_BUTTON: &str = "inline-flex cursor-pointer items-center rounded-md px-3 py-1 text-xs \
  font-medium text-muted-foreground transition-colors outline-none hover:text-foreground \
  focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-pressed:bg-background \
  aria-pressed:text-foreground aria-pressed:shadow-xs";

// ---------------------------------------------------------------------------
// Procedures (each has its own endpoint: always re-check access)
// ---------------------------------------------------------------------------

#[procedure]
async fn update_record(
  cx: &Cx,
  id: i32,
  rent_type: String,
  date: String,
  month: String,
  amount: String,
) -> Result<std::result::Result<String, String>> {
  let viewer = require_adder(cx).await?;
  let is_admin = viewer.access.is_admin();
  let state = context::<AppState>(cx);
  let input = RecordInput {
    rent_type,
    date,
    month,
    amount,
  };
  Ok(records::update(&state.db, id, is_admin, &input).await)
}

#[procedure]
async fn delete_record(cx: &Cx, id: i32) -> Result<std::result::Result<String, String>> {
  require_admin(cx).await?;
  let state = context::<AppState>(cx);
  Ok(records::delete(&state.db, id).await)
}

#[procedure]
async fn approve_record(cx: &Cx, id: i32) -> Result<std::result::Result<String, String>> {
  require_admin(cx).await?;
  let state = context::<AppState>(cx);
  Ok(records::approve(&state.db, id).await)
}

// ---------------------------------------------------------------------------
// View
// ---------------------------------------------------------------------------

/// `5 Mar 2026`.
fn date_label(date: chrono::NaiveDate) -> String {
  format!(
    "{} {} {}",
    date.day(),
    &MONTH_NAMES[date.month0() as usize][..3],
    date.year()
  )
}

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
  let e_added_by = signal(cx, String::new);
  let e_pending = signal(cx, || false);
  let o_kind = signal(cx, String::new);
  let o_date = signal(cx, String::new);
  let o_month = signal(cx, String::new);
  let o_amount = signal(cx, String::new);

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
            <div
                class="inline-flex items-center gap-1 rounded-lg border bg-muted/60 p-1"
                role="group"
                aria-label="Filter by type"
            >
                for (value, text) in FILTERS {
                    <button
                        type="button"
                        class=(FILTER_BUTTON)
                        :aria-pressed=$(if filter.get() == value {
                            "true"
                        } else {
                            "false"
                        })
                        @click=$(|_e: Event| {
                            filter.set(value.to_owned());
                            limit.set(PAGE);
                        })
                    >
                        (text)
                    </button>
                }
            </div>
            <div
                class="inline-flex items-center gap-1 rounded-lg border bg-muted/60 p-1"
                role="group"
                aria-label="Filter by approval"
            >
                for (value, text) in STATUS_FILTERS {
                    <button
                        type="button"
                        class=(FILTER_BUTTON)
                        :aria-pressed=$(if status.get() == value {
                            "true"
                        } else {
                            "false"
                        })
                        @click=$(|_e: Event| {
                            status.set(value.to_owned());
                            limit.set(PAGE);
                        })
                    >
                        (text)
                    </button>
                }
            </div>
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
                                let summary = format!(
                                    "{} {} for {}, paid on {}",
                                    inr(row.amount.into()),
                                    if row.rent_type == RentType::Rent {
                                        "rent"
                                    } else {
                                        "electricity"
                                    },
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
                                let editable = if is_admin {
                                    true
                                } else {
                                    row.rent_type == RentType::Rent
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
                                                                    e_added_by.set(added_by.clone());
                                                                    e_pending.set(pending);
                                                                    o_kind.set(kind_s.clone());
                                                                    o_date.set(date_s.clone());
                                                                    o_month.set(month_s.clone());
                                                                    o_amount.set(amount_s.clone());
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
    dialog(
        open: $(edit_open.get()),
        attrs: attributes! {
            id="edit-record-dialog"
            aria-labelledby="edit-record-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !edit_saving.get() {
                    edit_open.set(false);
                }
            })
            @click=$(|e: Event| if e.target.id == "edit-record-dialog" {
                if !edit_saving.get() {
                    edit_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-md" },
            dialog_header(
                dialog_title(
                    attrs: attributes! { id="edit-record-title" },
                    <span :hidden=$(edit_confirming.get())>"Edit record"</span>
                    <span :hidden=$(!edit_confirming.get())>"Save these changes?"</span>
                )
                dialog_description(
                    "Added by "
                    <span class="font-medium text-foreground">$(e_added_by.get())</span>
                )
            )
            <form
                id="edit-record-form"
                :hidden=$(edit_confirming.get())
                @submit=$(|e: Event| {
                    e.prevent_default();
                    edit_error.set("".to_owned());
                    edit_confirming.set(true);
                })
            >
                record_fields(
                    prefix: "edit",
                    kind: &e_kind,
                    date: &e_date,
                    month: &e_month,
                    amount: &e_amount,
                    show_kind: is_admin
                )
            </form>
            <div :hidden=$(!edit_confirming.get())>
                record_summary(
                    kind: &e_kind,
                    date: &e_date,
                    month: &e_month,
                    amount: &e_amount
                )
            </div>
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
            <p
                class="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-sm text-destructive"
                role="alert"
                :hidden=$(edit_error.get().is_empty())
            >
                $(edit_error.get())
            </p>
            dialog_footer(
                <div class="contents" :hidden=$(edit_confirming.get())>
                    button(
                        variant: ButtonVariant::Outline,
                        attrs: attributes! { type="button" @click=$(|_e: Event| edit_open.set(false)) },
                        "Cancel"
                    )
                    button(
                        attrs: attributes! {
                            type="submit"
                            form="edit-record-form"
                            class="gap-2"
                            :disabled=$(if e_amount.get().trim()
                                != o_amount.get().trim() {
                                false
                            } else if e_date.get() != o_date.get() {
                                false
                            } else if e_month.get() != o_month.get() {
                                false
                            } else if e_kind.get() != o_kind.get() {
                                false
                            } else {
                                true
                            })
                        },
                        icon(
                            data: iconify_icon!("lucide:save"),
                            attrs: attributes! { class="size-4" }
                        )
                        "Save"
                    )
                </div>
                <div class="contents" :hidden=$(!edit_confirming.get())>
                    button(
                        variant: ButtonVariant::Outline,
                        attrs: attributes! {
                            type="button"
                            :disabled=$(edit_saving.get())
                            @click=$(|_e: Event| edit_confirming.set(false))
                        },
                        "Back"
                    )
                    button(
                        attrs: attributes! {
                            type="button"
                            class="gap-2"
                            :disabled=$(edit_saving.get())
                            @click=$(async |_e: Event| {
                                edit_saving.set(true);
                                let result = update_record(
                                    e_id.get(),
                                    e_kind.get(),
                                    e_date.get(),
                                    e_month.get(),
                                    e_amount.get(),
                                ).await;
                                edit_saving.set(false);
                                if result.is_ok() {
                                    edit_open.set(false);
                                    edit_confirming.set(false);
                                    toast.set(
                                        Toast {
                                            seq: toast.get().seq + 1,
                                            kind: "success".to_owned(),
                                            title: "Record updated".to_owned(),
                                            description: result.unwrap(),
                                        },
                                    );
                                    version.increment();
                                } else {
                                    edit_error.set(result.unwrap_err());
                                    edit_confirming.set(false);
                                }
                            })
                        },
                        <span class="contents" :hidden=$(!edit_saving.get())>
                            icon(
                                data: iconify_icon!("lucide:loader-circle"),
                                attrs: attributes! { class="size-4 animate-spin" }
                            )
                        </span>
                        "Confirm"
                    )
                </div>
            )
        )
    )

    // ---------------- Approve ----------------
    alert_dialog(
        open: $(approve_open.get()),
        attrs: attributes! {
            id="approve-record-dialog"
            aria-labelledby="approve-record-title"
            aria-describedby="approve-record-description"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !approving.get() {
                    approve_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-md" },
            dialog_header(
                <div class="flex items-start gap-3">
                    <span
                        class="inline-flex size-9 shrink-0 items-center justify-center rounded-xl bg-emerald-500/10 text-emerald-700 dark:text-emerald-400"
                    >
                        icon(
                            data: iconify_icon!("lucide:badge-check"),
                            attrs: attributes! { class="size-4" }
                        )
                    </span>
                    <div class="flex flex-col gap-1.5">
                        dialog_title(
                            attrs: attributes! { id="approve-record-title" },
                            "Approve this payment?"
                        )
                        dialog_description(
                            attrs: attributes! { id="approve-record-description" },
                            <span class="font-medium text-foreground">
                                $(a_summary.get())
                            </span>
                            ", added by "
                            <span class="font-medium text-foreground">
                                $(a_added_by.get())
                            </span>
                            "."
                        )
                    </div>
                </div>
            )
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(approving.get())
                        @click=$(|_e: Event| approve_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(approving.get())
                        @click=$(async |_e: Event| {
                            approving.set(true);
                            let result = approve_record(a_id.get()).await;
                            approving.set(false);
                            approve_open.set(false);
                            if result.is_ok() {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Record approved".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                version.increment();
                            } else {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "error".to_owned(),
                                        title: "Could not approve".to_owned(),
                                        description: result.unwrap_err(),
                                    },
                                );
                            }
                        })
                    },
                    <span class="contents" :hidden=$(!approving.get())>
                        icon(
                            data: iconify_icon!("lucide:loader-circle"),
                            attrs: attributes! { class="size-4 animate-spin" }
                        )
                    </span>
                    <span class="contents" :hidden=$(approving.get())>
                        icon(
                            data: iconify_icon!("lucide:check"),
                            attrs: attributes! { class="size-4" }
                        )
                    </span>
                    "Approve"
                )
            )
        )
    )

    // ---------------- Delete ----------------
    alert_dialog(
        open: $(delete_open.get()),
        attrs: attributes! {
            id="delete-record-dialog"
            aria-labelledby="delete-record-title"
            aria-describedby="delete-record-description"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !deleting.get() {
                    delete_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-md" },
            dialog_header(
                <div class="flex items-start gap-3">
                    <span
                        class="inline-flex size-9 shrink-0 items-center justify-center rounded-xl bg-destructive/10 text-destructive"
                    >
                        icon(
                            data: iconify_icon!("lucide:triangle-alert"),
                            attrs: attributes! { class="size-4" }
                        )
                    </span>
                    <div class="flex flex-col gap-1.5">
                        dialog_title(
                            attrs: attributes! { id="delete-record-title" },
                            "Delete this payment?"
                        )
                        dialog_description(
                            attrs: attributes! { id="delete-record-description" },
                            <span class="font-medium text-foreground">
                                $(d_summary.get())
                            </span>
                            ", added by "
                            <span class="font-medium text-foreground">
                                $(d_added_by.get())
                            </span>
                            ". This cannot be undone."
                        )
                    </div>
                </div>
            )
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(deleting.get())
                        @click=$(|_e: Event| delete_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    variant: ButtonVariant::Destructive,
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(deleting.get())
                        @click=$(async |_e: Event| {
                            deleting.set(true);
                            let result = delete_record(d_id.get()).await;
                            deleting.set(false);
                            delete_open.set(false);
                            if result.is_ok() {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Record deleted".to_owned(),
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
                    <span class="contents" :hidden=$(!deleting.get())>
                        icon(
                            data: iconify_icon!("lucide:loader-circle"),
                            attrs: attributes! { class="size-4 animate-spin" }
                        )
                    </span>
                    <span class="contents" :hidden=$(deleting.get())>
                        icon(
                            data: iconify_icon!("lucide:trash-2"),
                            attrs: attributes! { class="size-4" }
                        )
                    </span>
                    "Delete"
                )
            )
        )
    )
})
}

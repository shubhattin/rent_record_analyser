//! "Add payment": an icon button beside the tabs (admins and adders) that opens a dialog with the
//! record form, then a confirmation step. The dialog itself ([`record_dialog`]) is
//! shared with "Edit" on the Records tab.
//!
//! Validation lives on the server only ([`crate::features::records::RecordInput`]):
//! the procedure returns the message, which the dialog shows.

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{IconData, icon, iconify::iconify_icon},
  runtime::{Event, Signal, procedure, signal},
  view::{Attributes, Child, View, attributes, component, view},
};

use crate::components::button::{ButtonSize, ButtonVariant, button};
use crate::components::dialog::{dialog_footer, dialog_title};
use crate::components::form_dialog::{busy_icon, dialog_frame, form_error, submit};
use crate::components::input::input;
use crate::components::label::label;
use crate::components::toast::Toast;
use crate::features::auth::require_adder;
use crate::features::records::{self, AMOUNT_MAX, RecordInput, default_month, today};
use crate::state::AppState;

/// Add a record as the signed-in user. `Ok(Ok(summary))` on success,
/// `Ok(Err(message))` for input errors.
#[procedure]
async fn add_record_proc(
  cx: &Cx,
  rent_type: String,
  date: String,
  month: String,
  amount: String,
) -> Result<std::result::Result<String, String>> {
  let viewer = require_adder(cx).await?;
  let state = context::<AppState>(cx);
  let input = RecordInput {
    rent_type,
    date,
    month,
    amount,
  };
  Ok(records::create(&state.db, &viewer.user.id, viewer.access.is_admin(), &input).await)
}

/// Segmented choice button classes (rent / electricity).
const KIND_BUTTON: &str = "flex flex-1 cursor-pointer items-center justify-center gap-2 rounded-md \
  border border-transparent px-3 py-2 text-sm font-medium text-muted-foreground transition-all \
  outline-none hover:text-foreground focus-visible:border-ring focus-visible:ring-[3px] \
  focus-visible:ring-ring/50 aria-pressed:border-border aria-pressed:bg-background \
  aria-pressed:text-foreground aria-pressed:shadow-xs";

/// `2026-03` → `March 2026` in the browser (Rust fallback for the server render).
pub fn month_text(month: &Signal<String>) -> topcoat::runtime::Expr<String> {
  topcoat::runtime::expr!({
    let m = month.get();
    raw!(
      "(() => { const s = ${m}.toString(); const d = new Date(s + '-01T00:00:00'); return new (${m}.constructor)(isNaN(d) ? s : d.toLocaleString('en-IN', { month: 'long', year: 'numeric' })); })()",
      records::month_label(&m)
    )
  })
}

/// Type, payment date, month and amount inputs bound to the given signals.
/// `prefix` keeps element ids unique between the add and edit dialogs.
#[component]
async fn record_fields(
  cx: &Cx,
  prefix: &str,
  kind: &Signal<String>,
  date: &Signal<String>,
  month: &Signal<String>,
  amount: &Signal<String>,
  show_kind: bool,
) -> Result<impl View> {
  let date_id = format!("{prefix}-date");
  let month_id = format!("{prefix}-month");
  let amount_id = format!("{prefix}-amount");
  let amount_max = AMOUNT_MAX.to_string();

  Ok(view! {
    <div class="flex flex-col gap-4">
        if show_kind {
            <div class="flex flex-col gap-2">
                <span class="text-sm font-medium">"Type"</span>
                <div
                    class="flex gap-1 rounded-lg border bg-muted/60 p-1"
                    role="group"
                    aria-label="Type"
                >
                    <button
                        type="button"
                        class=(KIND_BUTTON)
                        :aria-pressed=$(if kind.get() == "rent" {
                            "true"
                        } else {
                            "false"
                        })
                        @click=$(|_e: Event| kind.set("rent".to_owned()))
                    >
                        icon(
                            data: iconify_icon!("lucide:house"),
                            attrs: attributes! { class="size-4 text-sky-600 dark:text-sky-400" }
                        )
                        "Rent"
                    </button>
                    <button
                        type="button"
                        class=(KIND_BUTTON)
                        :aria-pressed=$(if kind.get() == "electricity" {
                            "true"
                        } else {
                            "false"
                        })
                        @click=$(|_e: Event| kind.set("electricity".to_owned()))
                    >
                        icon(
                            data: iconify_icon!("lucide:zap"),
                            attrs: attributes! { class="size-4 text-amber-600 dark:text-amber-400" }
                        )
                        "Electricity"
                    </button>
                </div>
            </div>
        }
        <div class="flex flex-col gap-2">
            label(attrs: attributes! { for=(&amount_id) }, "Amount")
            <div class="relative">
                <span
                    class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-sm text-muted-foreground"
                >
                    "₹"
                </span>
                input(
                    attrs: attributes! {
                        id=(&amount_id)
                        type="number"
                        inputmode="numeric"
                        min="1"
                        max=(&amount_max)
                        step="1"
                        required=""
                        placeholder="5000"
                        class="h-10 pl-7 text-base font-medium tabular-nums"
                        :value=$(amount.get())
                        @input=$(|e: Event| amount.set(e.target.value))
                    }
                )
            </div>
        </div>
        <div class="grid grid-cols-2 gap-3">
            <div class="flex flex-col gap-2">
                label(attrs: attributes! { for=(&month_id) }, "For month")
                input(
                    attrs: attributes! {
                        id=(&month_id)
                        type="month"
                        required=""
                        class="h-10"
                        :value=$(month.get())
                        @input=$(|e: Event| month.set(e.target.value))
                    }
                )
            </div>
            <div class="flex flex-col gap-2">
                label(attrs: attributes! { for=(&date_id) }, "Paid on")
                input(
                    attrs: attributes! {
                        id=(&date_id)
                        type="date"
                        required=""
                        class="h-10"
                        :value=$(date.get())
                        @input=$(|e: Event| date.set(e.target.value))
                    }
                )
            </div>
        </div>
    </div>
})
}

/// Summary shown on a confirmation step.
#[component]
async fn record_summary(
  cx: &Cx,
  kind: &Signal<String>,
  date: &Signal<String>,
  month: &Signal<String>,
  amount: &Signal<String>,
) -> Result<impl View> {
  let month_label = month_text(month);
  Ok(view! {
    <div class="flex flex-col gap-3 rounded-xl border bg-muted/40 p-4">
        <div class="flex items-center justify-between gap-3">
            <span class="flex items-center gap-2 text-sm text-muted-foreground">
                <span class="contents" :hidden=$(kind.get() != "rent")>
                    icon(
                        data: iconify_icon!("lucide:house"),
                        attrs: attributes! { class="size-4 text-sky-600 dark:text-sky-400" }
                    )
                    "Rent"
                </span>
                <span class="contents" :hidden=$(kind.get() != "electricity")>
                    icon(
                        data: iconify_icon!("lucide:zap"),
                        attrs: attributes! { class="size-4 text-amber-600 dark:text-amber-400" }
                    )
                    "Electricity"
                </span>
            </span>
            <span class="text-2xl font-semibold tracking-tight tabular-nums">
                "₹"
                $(amount.get().trim().to_owned())
            </span>
        </div>
        <div class="grid grid-cols-2 gap-3 text-sm">
            <div class="flex flex-col gap-0.5">
                <span class="text-xs text-muted-foreground">"For month"</span>
                <span class="font-medium">$(month_label)</span>
            </div>
            <div class="flex flex-col gap-0.5">
                <span class="text-xs text-muted-foreground">"Paid on"</span>
                <span class="font-medium tabular-nums">$(date.get())</span>
            </div>
        </div>
    </div>
})
}

/// The dialog to add or edit a record: the form, then a summary to confirm.
#[component]
pub async fn record_dialog(
  cx: &Cx,
  /// `add` or `edit`; the dialog's id is `<prefix>-record-dialog`.
  prefix: &str,
  open: &Signal<bool>,
  saving: &Signal<bool>,
  error: &Signal<String>,
  /// Whether it is at the second step.
  confirming: &Signal<bool>,
  kind: &Signal<String>,
  date: &Signal<String>,
  month: &Signal<String>,
  amount: &Signal<String>,
  show_kind: bool,
  #[into] header: Child<'_>,
  /// Content of the button that leads to the second step, and its attributes.
  #[into]
  next: Child<'_>,
  #[default] next_attrs: Attributes,
  confirm_text: &str,
  #[default] glyph: Option<IconData>,
  submit: Attributes,
  /// Shown above the buttons, in both steps.
  #[default]
  child: Child<'_>,
) -> Result<impl View> {
  let dialog_id = format!("{prefix}-record-dialog");
  let form_id = format!("{prefix}-record-form");
  Ok(view! {
    dialog_frame(
        id: &dialog_id,
        open: open,
        locked: saving,
        header: header,
        <form
            id=(&form_id)
            :hidden=$(confirming.get())
            @submit=$(|e: Event| {
                e.prevent_default();
                error.set("".to_owned());
                confirming.set(true);
            })
        >
            record_fields(
                prefix: prefix,
                kind: kind,
                date: date,
                month: month,
                amount: amount,
                show_kind: show_kind
            )
        </form>
        <div :hidden=$(!confirming.get())>
            record_summary(kind: kind, date: date, month: month, amount: amount)
        </div>
        (child)
        form_error(error: error)
        dialog_footer(
            <div class="contents" :hidden=$(confirming.get())>
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! { type="button" @click=$(|_e: Event| open.set(false)) },
                    "Cancel"
                )
                button(
                    attrs: attributes! { type="submit" form=(&form_id) class="gap-2" (next_attrs) },
                    (next)
                )
            </div>
            <div class="contents" :hidden=$(!confirming.get())>
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(saving.get())
                        @click=$(|_e: Event| confirming.set(false))
                    },
                    "Back"
                )
                button(
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(saving.get())
                        (submit)
                    },
                    busy_icon(busy: saving, glyph: glyph)
                    (confirm_text)
                )
            </div>
        )
    )
})
}

/// The add button and its dialog.
#[component]
pub async fn add_record(
  cx: &Cx,
  version: &Signal<usize>,
  toast: &Signal<Toast>,
  is_admin: bool,
) -> Result<impl View> {
  let today = today();
  let today_s = today.format("%Y-%m-%d").to_string();
  let month_s = default_month(today);

  let open = signal(cx, || false);
  let confirming = signal(cx, || false);
  let saving = signal(cx, || false);
  let error = signal(cx, String::new);
  let kind = signal(cx, || "rent".to_owned());
  let date = {
    let d = today_s.clone();
    signal(cx, move || d)
  };
  let month = {
    let m = month_s.clone();
    signal(cx, move || m)
  };
  let amount = signal(cx, String::new);

  Ok(view! {
    button(
        size: ButtonSize::Icon,
        attrs: attributes! {
            type="button"
            aria-label="Add payment"
            title="Add payment"
            class="brand-gradient shrink-0 self-center rounded-lg border-0 shadow-sm transition-[filter,box-shadow] hover:shadow-lg hover:brightness-110"
            @click=$(|_e: Event| {
                kind.set("rent".to_owned());
                date.set(today_s.clone());
                month.set(month_s.clone());
                amount.set("".to_owned());
                error.set("".to_owned());
                confirming.set(false);
                open.set(true);
            })
        },
        icon(data: iconify_icon!("lucide:plus"), attrs: attributes! { class="size-4" })
    )

    let confirming = &confirming;
    record_dialog(
        prefix: "add",
        open: &open,
        saving: &saving,
        error: &error,
        confirming: &confirming,
        kind: &kind,
        date: &date,
        month: &month,
        amount: &amount,
        show_kind: is_admin,
        header: view! {
            <div class="flex items-center gap-3">
                <span
                    class="brand-gradient inline-flex size-9 items-center justify-center rounded-xl text-primary-foreground"
                >
                    icon(
                        data: iconify_icon!("lucide:receipt-indian-rupee"),
                        attrs: attributes! { class="size-4" }
                    )
                </span>
                dialog_title(
                    attrs: attributes! { id="add-record-dialog-title" },
                    <span :hidden=$(confirming.get())>"Add payment"</span>
                    <span :hidden=$(!confirming.get())>"Confirm payment"</span>
                )
            </div>
        },
        next: view! {
            "Continue"
            icon(
                data: iconify_icon!("lucide:arrow-right"),
                attrs: attributes! { class="size-4" }
            )
        },
        confirm_text: "Add payment",
        glyph: Some(iconify_icon!("lucide:check")),
        submit: attributes! {
            @click=(submit!(
                  (open, saving, toast, version)
                  add_record_proc(kind.get(), date.get(), month.get(), amount.get());
                  ok "Payment added";
                  error error;
                  always { confirming.set(false); }
              ))
        }
    )
})
}

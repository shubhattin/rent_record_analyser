//! "Add payment": a button beside the summary stats (admins and adders) that opens a dialog with the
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
use crate::features::audit::Actor;
use crate::features::auth::require_adder;
use crate::features::lang::{self, shown};
use crate::features::records::{
  self, AMOUNT_MAX, NOTES_MAX, RecordInput, RenterOption, default_month, today,
};
use crate::state::AppState;
use crate::{t, tr};

/// Add a record as the signed-in user. `Ok(Ok(summary))` on success,
/// `Ok(Err(message))` for input errors.
#[procedure]
async fn add_record_proc(
  cx: &Cx,
  rent_type: String,
  date: String,
  month: String,
  amount: String,
  renter_id: String,
  notes: String,
) -> Result<std::result::Result<String, String>> {
  let viewer = require_adder(cx).await?;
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
    records::create(&state.db, actor, viewer.access.is_admin(), &input).await,
  ))
}

/// Segmented choice button classes (rent / electricity).
const KIND_BUTTON: &str = "flex flex-1 cursor-pointer items-center justify-center gap-2 rounded-md \
  border border-transparent px-3 py-2 text-sm font-medium text-muted-foreground transition-all \
  outline-none hover:text-foreground focus-visible:border-ring focus-visible:ring-[3px] \
  focus-visible:ring-ring/50 aria-pressed:border-border aria-pressed:bg-background \
  aria-pressed:text-foreground aria-pressed:shadow-xs";

/// One row of the renter picker.
const RENTER_ROW: &str = "group flex w-full cursor-pointer items-center justify-between gap-2 \
  rounded-md px-2.5 py-1.5 text-left text-sm transition-colors outline-none hover:bg-muted \
  focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-pressed:bg-primary/10 \
  aria-pressed:font-medium";

/// Explicit picker sentinel for an unlinked rent payment so admins can't create
/// one accidentally without clicking the option.
pub const BARE_VALUE: &str = "bare";

/// `(id, label)` pairs for [`record_dialog`]'s renter picker.
pub fn renter_choices(cx: &Cx, renters: &[RenterOption]) -> Vec<(String, String)> {
  renters
    .iter()
    .map(|r| (r.id.to_string(), r.label(cx)))
    .collect()
}

/// `2026-03` → `March 2026` in the browser, in the request's language (Rust
/// fallback for the server render).
pub fn month_text(cx: &Cx, month: &Signal<String>) -> topcoat::runtime::Expr<String> {
  let locale = lang::intl_locale(cx).to_owned();
  let lang = lang::lang(cx).slug().to_owned();
  topcoat::runtime::expr!({
    let m = month.get();
    raw!(
      "(() => { const s = ${m}.toString(); const d = new Date(s + '-01T00:00:00'); return new (${m}.constructor)(isNaN(d) ? s : d.toLocaleString(${locale}.toString(), { month: 'long', year: 'numeric' })); })()",
      lang::month_label_in(&lang, &m)
    )
  })
}

/// Whether nothing in `text` (lowercase) contains what is typed in `search`.
fn no_match(search: &Signal<String>, text: String) -> topcoat::runtime::Expr<bool> {
  topcoat::runtime::expr!({
    let typed = search.get();
    let wanted = raw!(
      "new (${typed}.constructor)(${typed}.toString().trim().toLowerCase())",
      typed.trim().to_lowercase()
    );
    !text.contains(wanted.trim())
  })
}

/// The opposite of [`no_match`].
fn any_match(search: &Signal<String>, text: String) -> topcoat::runtime::Expr<bool> {
  let none = no_match(search, text);
  topcoat::runtime::expr!(!none)
}

/// Picks `id` in the renter picker, pressed while it is the picked one.
#[component]
async fn renter_row(
  cx: &Cx,
  id: &str,
  text: &str,
  renter_id: &Signal<String>,
  search: &Signal<String>,
) -> Result<impl View> {
  let id = id.to_owned();
  let hidden = no_match(search, text.to_lowercase());
  Ok(view! {
    <button
        type="button"
        class=(RENTER_ROW)
        :hidden=(hidden)
        :aria-pressed=$(if renter_id.get() == id { "true" } else { "false" })
        @click=$(|_e: Event| {
            // Clears the search (it would still be there the next time the dialog
            // opens) and keeps the row in sight in the full list.
            renter_id.set(id.clone());
            search.set("".to_owned());
            let _js = raw!(
                "(() => { const row = ${_e}.inner.currentTarget; requestAnimationFrame(() => row.scrollIntoView({ block: 'nearest' })); })()",
                (),
            );
        })
    >
        <span class="min-w-0 truncate">(text)</span>
        icon(
            data: iconify_icon!("lucide:check"),
            attrs: attributes! {
                class="invisible size-4 shrink-0 text-primary group-aria-pressed:visible"
            }
        )
    </button>
})
}

/// Type, renter, amount, month, payment date and notes inputs bound to the given
/// signals. The renter picker is only shown for rent.
/// `prefix` keeps element ids unique between the add and edit dialogs.
#[component]
async fn record_fields(
  cx: &Cx,
  prefix: &str,
  kind: &Signal<String>,
  date: &Signal<String>,
  month: &Signal<String>,
  amount: &Signal<String>,
  renter_id: &Signal<String>,
  renter_search: &Signal<String>,
  notes: &Signal<String>,
  /// `(id, label)` of each renter.
  renters: &[(String, String)],
  /// Whether a payment may stay without a renter.
  allow_bare: bool,
  show_kind: bool,
) -> Result<impl View> {
  let date_id = format!("{prefix}-date");
  let month_id = format!("{prefix}-month");
  let amount_id = format!("{prefix}-amount");
  let renter_field_id = format!("{prefix}-renter");
  let notes_id = format!("{prefix}-notes");
  let amount_max = AMOUNT_MAX.to_string();
  let notes_max = NOTES_MAX.to_string();
  let bare = tr!(cx, add_bare);
  let search_placeholder = tr!(cx, add_search_renter);
  let notes_placeholder = tr!(cx, add_notes_placeholder);
  // Every row's text, one per line: the search matches one of them or none.
  let mut all_rows: Vec<String> = renters.iter().map(|(_, t)| t.to_lowercase()).collect();
  if allow_bare {
    all_rows.push(bare.to_lowercase());
  }
  let some_match = any_match(renter_search, all_rows.join("\n"));

  Ok(view! {
    <div class="flex flex-col gap-4">
        if show_kind {
            <div class="flex flex-col gap-2">
                <span class="text-sm font-medium">
                    (t!(record_field, field: "type"))
                </span>
                <div
                    class="flex gap-1 rounded-lg border bg-muted/60 p-1"
                    role="group"
                    aria-label=(t!(record_field, field: "type"))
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
                        (t!(common_rent))
                    </button>
                    <button
                        type="button"
                        class=(KIND_BUTTON)
                        :aria-pressed=$(if kind.get() == "electricity" {
                            "true"
                        } else {
                            "false"
                        })
                        @click=$(|_e: Event| {
                            kind.set("electricity".to_owned());
                            renter_id.set("".to_owned());
                        })
                    >
                        icon(
                            data: iconify_icon!("lucide:zap"),
                            attrs: attributes! { class="size-4 text-amber-600 dark:text-amber-400" }
                        )
                        (t!(common_electricity))
                    </button>
                </div>
            </div>
        }
        // Nothing here is `required`: it would block the form for electricity. The
        // dialog checks it.
        <div class="flex flex-col gap-2" :hidden=$(kind.get() != "rent")>
            <div class="flex items-baseline justify-between gap-3">
                label(
                    attrs: attributes! { for=(&renter_field_id) },
                    (t!(record_field, field: "renter"))
                )
                // The picked one, also when the search hides its row.
                <span class="min-w-0 truncate text-xs text-muted-foreground">
                    if allow_bare {
                        <span :hidden=$(renter_id.get() != BARE_VALUE)>(&bare)</span>
                    }
                    for (option, text) in renters {
                        let option = option.clone();
                        <span :hidden=$(renter_id.get() != option)>(text)</span>
                    }
                </span>
            </div>
            <div
                class="overflow-hidden rounded-lg border border-input bg-card shadow-xs dark:bg-input/30"
            >
                <div class="relative border-b">
                    icon(
                        data: iconify_icon!("lucide:search"),
                        attrs: attributes! {
                            class="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground"
                        }
                    )
                    // Enter is swallowed: it would submit the form.
                    <input
                        id=(&renter_field_id)
                        type="search"
                        class="h-9 w-full min-w-0 rounded-t-lg bg-transparent pr-2.5 pl-8 text-sm outline-none placeholder:text-muted-foreground focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:ring-inset"
                        placeholder=(&search_placeholder)
                        autocomplete="off"
                        :value=$(renter_search.get())
                        @input=$(|e: Event| renter_search.set(e.target.value))
                        @keydown=$(|e: Event| if e.key == "Enter" {
                            e.prevent_default();
                        })
                    >
                </div>
                <div
                    class="flex max-h-40 flex-col gap-0.5 overflow-y-auto p-1"
                    role="group"
                    aria-label=(t!(home_link, link: "renters"))
                >
                    if allow_bare {
                        renter_row(
                            id: BARE_VALUE,
                            text: &bare,
                            renter_id: renter_id,
                            search: renter_search
                        )
                    }
                    #[key(option.clone())]
                    for (option, text) in renters {
                        renter_row(
                            id: option,
                            text: text,
                            renter_id: renter_id,
                            search: renter_search
                        )
                    }
                    if renters.is_empty() {
                        <p class="px-2.5 py-1.5 text-xs text-muted-foreground">
                            (t!(add_no_renters))
                            " "
                            <a
                                href="/rooms?view=renters"
                                class="font-medium text-primary underline underline-offset-4"
                            >
                                (t!(add_manage_renters))
                            </a>
                        </p>
                    } else {
                        <p
                            class="px-2.5 py-1.5 text-xs text-muted-foreground"
                            :hidden=(some_match)
                        >
                            (t!(add_no_match))
                        </p>
                    }
                </div>
                if !renters.is_empty() {
                    <div class="border-t px-3.5 py-1.5 text-xs text-muted-foreground">
                        (t!(add_someone_missing))
                        " "
                        <a
                            href="/rooms?view=renters"
                            class="font-medium underline-offset-4 hover:text-foreground hover:underline"
                        >
                            (t!(add_manage_renters))
                        </a>
                    </div>
                }
            </div>
        </div>
        <div class="flex flex-col gap-2">
            label(
                attrs: attributes! { for=(&amount_id) },
                (t!(record_field, field: "amount"))
            )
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
                label(
                    attrs: attributes! { for=(&month_id) },
                    (t!(record_field, field: "month"))
                )
                input(
                    attrs: attributes! {
                        id=(&month_id)
                        type="month"
                        placeholder="YYYY-MM"
                        required=""
                        class="h-10"
                        :value=$(month.get())
                        @input=$(|e: Event| month.set(e.target.value))
                    }
                )
            </div>
            <div class="flex flex-col gap-2">
                label(
                    attrs: attributes! { for=(&date_id) },
                    (t!(record_field, field: "date"))
                )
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
        <div class="flex flex-col gap-2">
            label(
                attrs: attributes! { for=(&notes_id) },
                (t!(record_field, field: "notes"))
                " "
                <span class="font-normal text-muted-foreground">
                    (t!(common_optional))
                </span>
            )
            input(
                attrs: attributes! {
                    id=(&notes_id)
                    type="text"
                    maxlength=(&notes_max)
                    placeholder=(&notes_placeholder)
                    autocomplete="off"
                    class="h-10"
                    :value=$(notes.get())
                    @input=$(|e: Event| notes.set(e.target.value))
                }
            )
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
  renter_id: &Signal<String>,
  notes: &Signal<String>,
  renters: &[(String, String)],
) -> Result<impl View> {
  let month_label = month_text(cx, month);
  Ok(view! {
    <div class="flex flex-col gap-3 rounded-xl border bg-muted/40 p-4">
        <div class="flex items-center justify-between gap-3">
            <span class="flex items-center gap-2 text-sm text-muted-foreground">
                <span class="contents" :hidden=$(kind.get() != "rent")>
                    icon(
                        data: iconify_icon!("lucide:house"),
                        attrs: attributes! { class="size-4 text-sky-600 dark:text-sky-400" }
                    )
                    (t!(common_rent))
                </span>
                <span class="contents" :hidden=$(kind.get() != "electricity")>
                    icon(
                        data: iconify_icon!("lucide:zap"),
                        attrs: attributes! { class="size-4 text-amber-600 dark:text-amber-400" }
                    )
                    (t!(common_electricity))
                </span>
            </span>
            <span class="text-2xl font-semibold tracking-tight tabular-nums">
                "₹"
                $(amount.get().trim().to_owned())
            </span>
        </div>
        <div class="grid grid-cols-2 gap-3 text-sm">
            <div class="flex flex-col gap-0.5">
                <span class="text-xs text-muted-foreground">
                    (t!(record_field, field: "month"))
                </span>
                <span class="font-medium">$(month_label)</span>
            </div>
            <div class="flex flex-col gap-0.5">
                <span class="text-xs text-muted-foreground">
                    (t!(record_field, field: "date"))
                </span>
                <span class="font-medium tabular-nums">$(date.get())</span>
            </div>
            <div
                class="col-span-2 flex flex-col gap-0.5"
                :hidden=$(kind.get() != "rent")
            >
                <span class="text-xs text-muted-foreground">
                    (t!(record_field, field: "renter"))
                </span>
                <span
                    class="text-muted-foreground"
                    :hidden=$(renter_id.get() != BARE_VALUE)
                >
                    (t!(add_bare_short))
                </span>
                // One per renter, all but the selected one hidden.
                for (option, text) in renters {
                    let option = option.clone();
                    <span class="font-medium" :hidden=$(renter_id.get() != option)>
                        (text)
                    </span>
                }
            </div>
            <div
                class="col-span-2 flex min-w-0 flex-col gap-0.5"
                :hidden=$(notes.get().trim().is_empty())
            >
                <span class="text-xs text-muted-foreground">
                    (t!(record_field, field: "notes"))
                </span>
                <span class="break-words">$(notes.get())</span>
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
  renter_id: &Signal<String>,
  renter_search: &Signal<String>,
  notes: &Signal<String>,
  /// `(id, label)` of each renter that can be picked (see [`renter_choices`]).
  renters: &[(String, String)],
  /// Whether a payment may stay without a renter (admins).
  allow_bare: bool,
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
  let need_renter_or_bare = tr!(cx, add_err_renter_or_bare);
  let need_renter = tr!(cx, record_err_renter_required);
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
                let missing = if kind.get() == "rent" {
                    renter_id.get().is_empty()
                } else {
                    false
                };
                if missing {
                    error.set(
                        if allow_bare {
                            need_renter_or_bare.clone()
                        } else {
                            need_renter.clone()
                        },
                    );
                } else {
                    error.set("".to_owned());
                    confirming.set(true);
                }
            })
        >
            record_fields(
                prefix: prefix,
                kind: kind,
                date: date,
                month: month,
                amount: amount,
                renter_id: renter_id,
                renter_search: renter_search,
                notes: notes,
                renters: renters,
                allow_bare: allow_bare,
                show_kind: show_kind
            )
        </form>
        <div :hidden=$(!confirming.get())>
            record_summary(
                kind: kind,
                date: date,
                month: month,
                amount: amount,
                renter_id: renter_id,
                notes: notes,
                renters: renters
            )
        </div>
        (child)
        form_error(error: error)
        dialog_footer(
            <div class="contents" :hidden=$(confirming.get())>
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! { type="button" @click=$(|_e: Event| open.set(false)) },
                    (t!(common_cancel))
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
                    (t!(common_back))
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
  let renters = records::renter_options(&context::<AppState>(cx).db)
    .await
    .unwrap_or_else(|e| {
      eprintln!("loading renters failed: {e}");
      Vec::new()
    });
  let renters = renter_choices(cx, &renters);
  let added = tr!(cx, add_done);
  let confirm_text = tr!(cx, add_payment);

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
  let renter_id = signal(cx, String::new);
  let renter_search = signal(cx, String::new);
  let notes = signal(cx, String::new);

  Ok(view! {
    button(
        size: ButtonSize::Md,
        attrs: attributes! {
            type="button"
            aria-label=(t!(add_payment))
            title=(t!(add_payment))
            class="brand-gradient self-center border-0 shadow-sm transition-[filter,box-shadow] hover:shadow-lg hover:brightness-110 max-sm:gap-1.5 max-sm:px-3"
            @click=$(|_e: Event| {
                kind.set("rent".to_owned());
                date.set(today_s.clone());
                month.set(month_s.clone());
                amount.set("".to_owned());
                renter_id.set("".to_owned());
                renter_search.set("".to_owned());
                notes.set("".to_owned());
                error.set("".to_owned());
                confirming.set(false);
                open.set(true);
            })
        },
        icon(data: iconify_icon!("lucide:plus"), attrs: attributes! { class="size-4" })
        <span class="sm:hidden">(t!(common_add))</span>
        <span class="max-sm:hidden">(t!(add_payment))</span>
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
        renter_id: &renter_id,
        renter_search: &renter_search,
        notes: &notes,
        renters: &renters,
        allow_bare: is_admin,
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
                    <span :hidden=$(confirming.get())>(t!(add_payment))</span>
                    <span :hidden=$(!confirming.get())>(t!(add_confirm_title))</span>
                )
            </div>
        },
        next: view! {
            (t!(common_continue))
            icon(
                data: iconify_icon!("lucide:arrow-right"),
                attrs: attributes! { class="size-4" }
            )
        },
        confirm_text: &confirm_text,
        glyph: Some(iconify_icon!("lucide:check")),
        submit: attributes! {
            @click=(submit!(
                        (open, saving, toast, version)
                        add_record_proc(
                            kind.get(),
                            date.get(),
                            month.get(),
                            amount.get(),
                            if renter_id.get() == BARE_VALUE {
                                "".to_owned()
                            } else {
                                renter_id.get()
                            },
                            notes.get()
                        );
                        ok added;
                        error error;
                        always { confirming.set(false); }
                    ))
        }
    )
})
}

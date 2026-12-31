//! "Withheld rent" on the Trends tab: rent a collector kept back or handed over
//! later ([`crate::features::holds`]), with the dialogs to record and delete entries.
//!
//! Who sees what:
//! - admins: every collector; record for themselves or any collector; delete;
//! - viewers: every collector, read-only;
//! - adders allowed to withhold: only their own entries, and record only those;
//! - other adders: nothing (the entries are not even loaded).

use std::collections::HashMap;

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, procedure, shard, signal},
  view::{View, ViewExt, attributes, view},
};

use crate::components::button::{ButtonSize, ButtonVariant, button};
use crate::components::form_dialog::{Tone, form_dialog, submit};
use crate::components::segments::segments;
use crate::components::toast::Toast;
use crate::entities::collector_holds::HoldKind;
use crate::entities::user_permissions;
use crate::features::audit::Actor;
use crate::features::auth::{
  Access, User, Viewer, require_access, require_admin, require_withholder, user_names,
};
use crate::features::holds::{self, HoldInput, HolderBalance};
use crate::features::permissions;
use crate::features::records::{date_label, default_month, inr, today};
use crate::state::AppState;
use crate::views::rooms::widgets::{Answer, money_field, month_short, select_field, text_field};

/// Entries shown at first, and added by each "Load more".
const PAGE: usize = 8;
/// Upper bound for the client-controlled limit.
const LIMIT_MAX: usize = 500;

const KINDS: [(&str, &str); 2] = [("held", "Withheld"), ("settled", "Handed over")];

/// Whose entries a viewer may see.
#[derive(Debug, PartialEq, Eq)]
enum Scope<'a> {
  Everyone,
  /// Only this user's.
  Own(&'a str),
  Nothing,
}

fn scope(viewer: &Viewer) -> Scope<'_> {
  match viewer.access {
    Access::Admin | Access::Viewer => Scope::Everyone,
    Access::Adder if viewer.can_withhold => Scope::Own(&viewer.user.id),
    Access::Adder => Scope::Nothing,
  }
}

/// Whose entry a new one is. Only an admin can record for someone else: for anyone
/// else `requested` (client input) is ignored.
fn effective_holder<'a>(viewer: &'a Viewer, requested: &'a str) -> &'a str {
  let requested = requested.trim();
  if viewer.access.is_admin() && !requested.is_empty() {
    requested
  } else {
    &viewer.user.id
  }
}

/// Who an admin can record for: themselves, every adder, and anyone who already has
/// entries (they may have stopped being an adder while still holding money).
fn collector_ids<'a>(
  me: &'a User,
  listed: &'a [user_permissions::Model],
  holders: &'a [HolderBalance],
) -> Vec<&'a str> {
  let adders = listed
    .iter()
    .filter(|p| Access::parse(&p.role) == Some(Access::Adder))
    .map(|p| p.user_id.as_str());
  let mut ids = vec![me.id.as_str()];
  for id in adders.chain(holders.iter().map(|h| h.holder_id.as_str())) {
    if !ids.contains(&id) {
      ids.push(id);
    }
  }
  ids
}

/// Display name, or a short id that still tells two unknown users apart.
fn name_of(names: &HashMap<String, String>, user_id: &str) -> String {
  names.get(user_id).cloned().unwrap_or_else(|| {
    let short: String = user_id.chars().take(6).collect();
    format!("Unknown ({short})")
  })
}

/// `₹3,000 held`, or for someone who handed over more than was recorded as withheld,
/// `₹500 extra handed over`.
fn balance_text(current_held: i64) -> String {
  if current_held < 0 {
    format!("{} extra handed over", inr(-current_held))
  } else {
    format!("{} held", inr(current_held))
  }
}

/// Record withheld or handed over rent. Only admins may record handovers
/// (`settled`) or choose another collector's `holder_id`.
#[procedure]
async fn add_hold_proc(
  cx: &Cx,
  holder_id: String,
  kind: String,
  amount: String,
  month: String,
  date: String,
  notes: String,
) -> Result<Answer> {
  let viewer = require_withholder(cx).await?;
  if !viewer.access.is_admin() && kind.trim() != HoldKind::Held.slug() {
    return Ok(Err("Only admins can record handovers.".to_owned()));
  }
  let db = &context::<AppState>(cx).db;
  let holder = effective_holder(viewer, &holder_id);
  let holder_name = if holder == viewer.user.id {
    Some(viewer.user.name.clone())
  } else {
    let known = match permissions::list(db).await {
      Ok(listed) => match holds::summary(db, Some(holder), "").await {
        Ok(own) => collector_ids(&viewer.user, &listed, &own.holders).contains(&holder),
        Err(e) => return Ok(Err(e)),
      },
      Err(e) => return Ok(Err(e)),
    };
    if !known {
      return Ok(Err("Choose a collector from the list".to_owned()));
    }
    user_names(cx, &[holder]).await.remove(holder)
  };
  let input = HoldInput {
    holder_id: holder.to_owned(),
    kind,
    date,
    month,
    amount,
    notes,
  };
  Ok(
    holds::create(
      db,
      Actor::from_viewer(viewer),
      &input,
      holder_name.as_deref(),
    )
    .await,
  )
}

#[procedure]
async fn delete_hold_proc(cx: &Cx, id: i32) -> Result<Answer> {
  let viewer = require_admin(cx).await?;
  let db = &context::<AppState>(cx).db;
  Ok(holds::delete(db, Actor::from_viewer(viewer), id).await)
}

#[shard]
pub async fn holds_panel(
  cx: &Cx,
  version: Signal<usize>,
  toast: Signal<Toast>,
) -> Result<impl View> {
  let viewer = require_access(cx).await?;
  let holder_filter = match scope(viewer) {
    Scope::Everyone => None,
    Scope::Own(id) => Some(id),
    Scope::Nothing => return Ok(view! {}.boxed()),
  };
  let _ = version.get();
  let sees_all = holder_filter.is_none();
  let is_admin = viewer.access.is_admin();
  let can_record = viewer.can_withhold;

  let limit = signal(cx, || PAGE);
  // Record an entry.
  let a_open = signal(cx, || false);
  let a_saving = signal(cx, || false);
  let a_error = signal(cx, String::new);
  let a_holder = signal(cx, String::new);
  let a_kind = signal(cx, || "held".to_owned());
  let a_amount = signal(cx, String::new);
  let a_month = signal(cx, String::new);
  let a_date = signal(cx, String::new);
  let a_notes = signal(cx, String::new);
  // Delete an entry.
  let d_open = signal(cx, || false);
  let d_saving = signal(cx, || false);
  let d_id = signal(cx, || 0i32);
  let d_title = signal(cx, String::new);

  let shown = limit.get().clamp(1, LIMIT_MAX);
  let db = &context::<AppState>(cx).db;
  let month_now = default_month(today());
  let date_now = today().to_string();
  let mut error = None;
  let summary = holds::summary(db, holder_filter, &month_now)
    .await
    .unwrap_or_else(|e| {
      error = Some(e);
      Default::default()
    });
  let (rows, total) = holds::list(db, holder_filter, shown as u64)
    .await
    .unwrap_or_else(|e| {
      error = Some(e);
      Default::default()
    });
  let listed = if is_admin {
    permissions::list(db).await.unwrap_or_else(|e| {
      error = Some(e);
      Default::default()
    })
  } else {
    Vec::new()
  };
  let remaining = total.saturating_sub(rows.len() as u64);
  // At the cap a larger limit changes nothing.
  let more = remaining > 0 && shown < LIMIT_MAX;

  // Adders see only their own entries, so they need no names.
  let collectors = if is_admin {
    collector_ids(&viewer.user, &listed, &summary.holders)
  } else {
    Vec::new()
  };
  let mut names = if sees_all {
    let mut ids = collectors.clone();
    ids.extend(summary.holders.iter().map(|h| h.holder_id.as_str()));
    ids.retain(|id| *id != viewer.user.id);
    user_names(cx, &ids).await
  } else {
    HashMap::new()
  };
  names.insert(viewer.user.id.clone(), viewer.user.name.clone());
  let collector_options: Vec<(String, String)> = collectors
    .iter()
    .map(|id| {
      let name = name_of(&names, id);
      let text = if *id == viewer.user.id {
        format!("Me ({name})")
      } else {
        name
      };
      ((*id).to_owned(), text)
    })
    .collect();
  let balances: Vec<(String, String, bool)> = summary
    .holders
    .iter()
    .filter(|h| h.current_held != 0)
    .map(|h| {
      (
        name_of(&names, &h.holder_id),
        balance_text(h.current_held),
        h.current_held > 0,
      )
    })
    .collect();
  let all_settled = summary.current_held == 0 && total > 0;
  let my_held = summary.holders.first().map_or(0, |h| h.current_held);
  let my_held_text = if my_held < 0 {
    balance_text(my_held)
  } else {
    inr(my_held)
  };
  let subtitle = if sees_all {
    "Rent collected from renters that a collector is still holding or has handed over."
  } else {
    "Rent you held back from collections or handed over."
  };
  let me = viewer.user.id.clone();
  let loaded = error.is_none();

  Ok(
    view! {
        <section
            class="flex flex-col gap-4 rounded-xl border border-border/80 bg-card p-4 shadow-xs"
        >
            <div class="flex flex-wrap items-start justify-between gap-3">
                <div class="flex min-w-0 items-start gap-3">
                    <span
                        class="inline-flex size-9 shrink-0 items-center justify-center rounded-xl bg-amber-500/15 text-amber-700 dark:text-amber-400"
                    >
                        icon(
                            data: iconify_icon!("lucide:hand-coins"),
                            attrs: attributes! { class="size-4" }
                        )
                    </span>
                    <div class="flex min-w-0 flex-col gap-0.5">
                        <h3 class="text-sm font-semibold">"Withheld rent"</h3>
                        <p class="text-xs text-muted-foreground">(subtitle)</p>
                    </div>
                </div>
                if can_record {
                    button(
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        attrs: attributes! {
                            type="button"
                            class="gap-1.5 max-sm:w-full"
                            @click=$(|_e: Event| {
                                a_holder.set(me.clone());
                                a_kind.set("held".to_owned());
                                a_amount.set("".to_owned());
                                a_month.set(month_now.clone());
                                a_date.set(date_now.clone());
                                a_notes.set("".to_owned());
                                a_error.set("".to_owned());
                                a_open.set(true);
                            })
                        },
                        icon(
                            data: iconify_icon!("lucide:plus"),
                            attrs: attributes! { class="size-3.5" }
                        )
                        if is_admin {
                            "Record withheld / handover"
                        } else {
                            "Record withheld"
                        }
                    )
                }
            </div>

            if let Some(error) = &error {
                <p class="text-sm text-destructive" role="alert">(error)</p>
            }

            // ---- Balances ----
            if loaded {
                if sees_all {
                    if total > 0 {
                        <div class="flex flex-wrap items-center gap-2 text-sm">
                            if all_settled {
                                <span
                                    class="font-medium text-emerald-700 dark:text-emerald-400"
                                >
                                    "All handed over (₹0 held)"
                                </span>
                            } else {
                                <span class="font-medium tabular-nums">
                                    "Currently held: "
                                    (inr(summary.current_held))
                                </span>
                            }
                            for (name, text, holding) in &balances {
                                <span
                                    class=(if *holding {
                                        "rounded-full border border-amber-500/30 bg-amber-500/10 px-2.5 py-0.5 text-xs font-medium text-amber-700 tabular-nums dark:text-amber-300"
                                    } else {
                                        "rounded-full border bg-muted px-2.5 py-0.5 text-xs font-medium text-muted-foreground tabular-nums"
                                    })
                                >
                                    (name)
                                    ": "
                                    (text)
                                </span>
                            }
                        </div>
                    }
                } else {
                    <p class="text-sm font-medium tabular-nums">
                        "Currently held by you: "
                        (&my_held_text)
                    </p>
                }
            }

            // ---- Entries ----
            if !rows.is_empty() {
                <ul class="flex flex-col divide-y rounded-lg border">
                    #[key(row.id)]
                    for row in &rows {
                        let row_id = row.id;
                        let held = row.kind == HoldKind::Held;
                        let kind = row.kind.label();
                        let name = name_of(&names, &row.holder_id);
                        let amount = inr(row.amount.into());
                        let signed = if held {
                            format!("+{amount}")
                        } else {
                            format!("−{amount}")
                        };
                        let month = month_short(&row.month);
                        let when = format!("{} · for {month}", date_label(row.date));
                        let delete_title = format!(
                            "{kind} {amount} for {month} ({name})",
                        );
                        <li class="flex items-center gap-2 px-3 py-2">
                            <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                                <div class="flex flex-wrap items-center gap-2">
                                    <span
                                        class=(if held {
                                            "rounded-md border border-amber-500/30 bg-amber-500/10 px-1.5 py-0.5 text-xs font-medium text-amber-700 dark:text-amber-300"
                                        } else {
                                            "rounded-md border border-emerald-500/30 bg-emerald-500/10 px-1.5 py-0.5 text-xs font-medium text-emerald-700 dark:text-emerald-300"
                                        })
                                    >
                                        (kind)
                                    </span>
                                    if sees_all {
                                        <span class="min-w-0 truncate text-sm font-medium">
                                            (&name)
                                        </span>
                                    }
                                </div>
                                <span class="text-xs text-muted-foreground tabular-nums">
                                    (&when)
                                </span>
                                if let Some(notes) = &row.notes {
                                    <span
                                        class="text-xs break-words whitespace-pre-line text-muted-foreground"
                                    >
                                        (notes)
                                    </span>
                                }
                            </div>
                            <span
                                class=(if held {
                                    "shrink-0 text-sm font-semibold text-amber-700 tabular-nums dark:text-amber-300"
                                } else {
                                    "shrink-0 text-sm font-semibold text-emerald-700 tabular-nums dark:text-emerald-300"
                                })
                            >
                                (&signed)
                            </span>
                            if is_admin {
                                button(
                                    variant: ButtonVariant::Ghost,
                                    size: ButtonSize::Icon,
                                    attrs: attributes! {
                                        type="button"
                                        aria-label="Delete entry"
                                        title="Delete entry"
                                        class="[&]:size-8 text-muted-foreground hover:text-destructive"
                                        @click=$(|_e: Event| {
                                            d_id.set(row_id);
                                            d_title.set(delete_title.clone());
                                            d_open.set(true);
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
            } else if loaded {
                <p
                    class="rounded-lg border border-dashed px-3 py-4 text-center text-sm text-muted-foreground"
                >
                    "No withheld rent recorded yet."
                </p>
            }
            if more {
                <div class="flex justify-center">
                    button(
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        attrs: attributes! {
                            type="button"
                            @click=$(|_e: Event| limit.set(limit.get() + PAGE))
                        },
                        "Load more"
                    )
                </div>
            }
        </section>

        // Borrowed: the nested `view!` would move it.
        let d_title = &d_title;

        // ---------------- Record an entry ----------------
        if can_record {
            form_dialog(
                id: "hold-dialog",
                open: &a_open,
                saving: &a_saving,
                error: Some(&a_error),
                badge: Some(iconify_icon!("lucide:hand-coins")),
                title: view! {
                    if is_admin {
                        "Record withheld / handover"
                    } else {
                        "Record withheld rent"
                    }
                },
                description: view! {
                    if is_admin {
                        "Rent already collected from renters that was kept back, or handed over to the owner later."
                    } else {
                        "Rent already collected from renters that you kept back. An admin records when you hand it over."
                    }
                },
                submit_text: "Record",
                glyph: Some(iconify_icon!("lucide:check")),
                submit: attributes! {
                    @click=(submit!(
                    (a_open, a_saving, toast, version)
                    add_hold_proc(
                        a_holder.get(),
                        a_kind.get(),
                        a_amount.get(),
                        a_month.get(),
                        a_date.get(),
                        a_notes.get()
                    );
                    ok "Entry recorded";
                    error a_error
                ))
                },
                <div class="flex flex-col gap-4">
                    if is_admin {
                        segments(label: "Kind", options: &KINDS, value: &a_kind)
                        select_field(
                            id: "hold-holder",
                            title: "Collector",
                            value: &a_holder,
                            options: &collector_options
                        )
                    }
                    money_field(
                        id: "hold-amount",
                        title: "Amount",
                        value: &a_amount,
                        required: true
                    )
                    <div class="grid grid-cols-2 gap-3">
                        text_field(
                            id: "hold-month",
                            title: "For month",
                            value: &a_month,
                            kind: Some("month"),
                            placeholder: Some("YYYY-MM"),
                            required: true
                        )
                        text_field(
                            id: "hold-date",
                            title: "Date",
                            value: &a_date,
                            kind: Some("date"),
                            required: true
                        )
                    </div>
                    text_field(
                        id: "hold-notes",
                        title: "Notes",
                        value: &a_notes,
                        placeholder: Some(
                            "e.g. Cash kept for expenses / Handed over via UPI",
                        )
                    )
                </div>
            )
        }

        // ---------------- Delete an entry ----------------
        if is_admin {
            form_dialog(
                id: "hold-delete-dialog",
                open: &d_open,
                saving: &d_saving,
                alert: true,
                tone: Tone::Danger,
                title: view! { "Delete this entry?" },
                description: view! {
                    <span class="font-medium text-foreground">$(d_title.get())</span>
                    " is deleted for good, and the amount held changes accordingly."
                },
                submit_text: "Delete",
                glyph: Some(iconify_icon!("lucide:trash-2")),
                submit: attributes! {
                    @click=(submit!(
                    (d_open, d_saving, toast, version)
                    delete_hold_proc(d_id.get());
                    ok "Entry deleted";
                    failed "Could not delete"
                ))
                }
            )
        }
    }
    .boxed(),
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  fn viewer(access: Access, can_withhold: bool) -> Viewer {
    Viewer {
      user: User {
        id: "me".to_owned(),
        name: "Me".to_owned(),
        email: String::new(),
        email_verified: true,
        role: String::new(),
        banned: None,
      },
      access,
      can_withhold,
    }
  }

  #[test]
  fn adders_see_only_their_own_entries() {
    assert_eq!(scope(&viewer(Access::Admin, true)), Scope::Everyone);
    assert_eq!(scope(&viewer(Access::Viewer, false)), Scope::Everyone);
    assert_eq!(scope(&viewer(Access::Adder, true)), Scope::Own("me"));
    assert_eq!(scope(&viewer(Access::Adder, false)), Scope::Nothing);
  }

  #[test]
  fn only_admins_record_for_others() {
    let admin = viewer(Access::Admin, true);
    assert_eq!(effective_holder(&admin, " other "), "other");
    assert_eq!(effective_holder(&admin, "  "), "me");
    let adder = viewer(Access::Adder, true);
    assert_eq!(effective_holder(&adder, "other"), "me");
  }

  #[test]
  fn collectors_are_self_adders_and_holders() {
    let row = |id: &str, role: &str| user_permissions::Model {
      user_id: id.to_owned(),
      role: role.to_owned(),
      can_withhold: false,
      created_at: crate::utils::db::now(),
    };
    let listed = [
      row("a", "adder"),
      row("v", "viewer"),
      row("gone", "none"),
      row("left", "none"),
    ];
    let holders = ["a", "left", "me"].map(|id| HolderBalance {
      holder_id: id.to_owned(),
      ..HolderBalance::default()
    });
    let me = viewer(Access::Admin, true).user;
    assert_eq!(collector_ids(&me, &listed, &holders), ["me", "a", "left"]);
  }

  #[test]
  fn kinds_match_the_entity() {
    for (slug, text) in KINDS {
      assert_eq!(HoldKind::parse(slug).map(HoldKind::label), Some(text));
    }
  }

  #[test]
  fn balances_read_as_text() {
    assert_eq!(balance_text(3_000), "₹3,000 held");
    assert_eq!(balance_text(-500), "₹500 extra handed over");
  }
}

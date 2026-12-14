//! Monthly tab and the summary numbers.
//!
//! - [`overview_panel`]: years → months (accordion) → payments by date, for the
//!   most recent months; "Show more" grows the window on the server (the shard
//!   re-renders with the new `months` value, no client-side data handling).
//!   Pending (unapproved) payments are underlined, for admins only.
//! - [`summary_tiles`]: headline numbers (Trends tab).
//! - [`summary_footer`]: the same numbers as one line at the bottom of the page.

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, shard, signal},
  view::{View, attributes, view},
};

use crate::components::accordion::{
  accordion, accordion_content, accordion_item, accordion_trigger,
};
use crate::components::button::{ButtonVariant, button};
use crate::components::empty::empty;
use crate::features::auth::require_access;
use crate::features::records::{self, DayGroup, MONTH_NAMES, inr, month_label, ordinal, today};
use crate::state::AppState;

/// Months shown at first, and added by each "Show more".
const MONTH_STEP: usize = 4;
/// Upper bound for the client-controlled window (50 years).
const MONTHS_MAX: usize = 600;

/// Dashed amber underline marking a payment that waits for approval.
pub const PENDING_MARK: &str =
  "underline decoration-amber-500 decoration-dashed decoration-2 underline-offset-4";

fn load_error(e: impl std::fmt::Display) -> String {
  eprintln!("loading records failed: {e}");
  "Database error, try again.".to_owned()
}

// ---------------------------------------------------------------------------
// Summary numbers
// ---------------------------------------------------------------------------

struct Summary {
  /// Newest month with records and its net.
  latest: Option<(String, i64)>,
  year: String,
  this_year: i64,
  /// Average rent over the last (up to) 12 months that have records.
  avg_rent: i64,
  /// Records awaiting approval (admins only; 0 otherwise).
  pending: u64,
}

async fn summary(cx: &Cx, is_admin: bool) -> std::result::Result<Summary, String> {
  let db = &context::<AppState>(cx).db;
  let totals = records::monthly_totals(db).await.map_err(load_error)?;
  let pending = if is_admin {
    records::pending_count(db).await.unwrap_or(0)
  } else {
    0
  };
  let year = today().format("%Y").to_string();
  let this_year = totals
    .iter()
    .filter(|t| t.month.starts_with(&year))
    .map(records::MonthTotal::net)
    .sum();
  let recent: Vec<_> = totals.iter().rev().take(12).collect();
  let avg_rent = if recent.is_empty() {
    0
  } else {
    recent.iter().map(|t| t.rent).sum::<i64>() / recent.len() as i64
  };
  Ok(Summary {
    latest: totals.last().map(|t| (t.month.clone(), t.net())),
    year,
    this_year,
    avg_rent,
    pending,
  })
}

struct Tile {
  label: &'static str,
  value: String,
  hint: String,
  glyph: topcoat::icon::IconData,
  tone: &'static str,
}

#[shard]
pub async fn summary_tiles(cx: &Cx, version: Signal<usize>) -> Result<impl View> {
  let viewer = require_access(cx).await?;
  let _ = version.get();
  let loaded = summary(cx, viewer.access.is_admin()).await;
  let mut tiles = Vec::new();
  if let Ok(s) = &loaded {
    tiles.push(Tile {
      label: "Latest month",
      value: inr(s.latest.as_ref().map_or(0, |l| l.1)),
      hint: s
        .latest
        .as_ref()
        .map_or_else(String::new, |l| month_label(&l.0)),
      glyph: iconify_icon!("lucide:calendar-check"),
      tone: "bg-primary/10 text-primary",
    });
    tiles.push(Tile {
      label: "This year",
      value: inr(s.this_year),
      hint: s.year.clone(),
      glyph: iconify_icon!("lucide:wallet"),
      tone: "bg-emerald-500/10 text-emerald-700 dark:text-emerald-400",
    });
    tiles.push(Tile {
      label: "Average rent",
      value: inr(s.avg_rent),
      hint: "Per month".to_owned(),
      glyph: iconify_icon!("lucide:trending-up"),
      tone: "bg-sky-500/10 text-sky-700 dark:text-sky-400",
    });
    if s.pending > 0 {
      tiles.push(Tile {
        label: "Awaiting approval",
        value: s.pending.to_string(),
        hint: "Records tab".to_owned(),
        glyph: iconify_icon!("lucide:hourglass"),
        tone: "bg-amber-500/15 text-amber-700 dark:text-amber-400",
      });
    }
  }
  let error = loaded.err();
  let grid = if tiles.len() > 3 {
    "grid grid-cols-2 gap-3 lg:grid-cols-4"
  } else {
    "grid grid-cols-2 gap-3 sm:grid-cols-3"
  };

  Ok(view! {
    <section class=(grid)>
        if let Some(error) = &error {
            <p class="col-span-full text-sm text-destructive">(error)</p>
        }
        for tile in tiles {
            <div
                class="flex flex-col gap-3 rounded-xl border border-border/80 bg-card p-4 shadow-xs"
            >
                <div class="flex items-center justify-between gap-2">
                    <span class="text-xs font-medium text-muted-foreground">
                        (tile.label)
                    </span>
                    <span
                        class=(topcoat::view::class!(
                            "inline-flex size-7 items-center justify-center rounded-lg",
                            tile.tone,
                        ))
                    >
                        icon(data: tile.glyph, attrs: attributes! { class="size-4" })
                    </span>
                </div>
                <div class="flex flex-col gap-0.5">
                    <span
                        class="text-xl font-semibold tracking-tight tabular-nums sm:text-2xl"
                    >
                        (&tile.value)
                    </span>
                    <span class="truncate text-xs text-muted-foreground">
                        (&tile.hint)
                    </span>
                </div>
            </div>
        }
    </section>
})
}

#[shard]
pub async fn summary_footer(cx: &Cx, version: Signal<usize>) -> Result<impl View> {
  let viewer = require_access(cx).await?;
  let _ = version.get();
  let loaded = summary(cx, viewer.access.is_admin()).await.ok();

  Ok(view! {
    <footer class="border-t border-border/70">
        <div
            class="mx-auto flex max-w-5xl flex-wrap items-center gap-x-5 gap-y-1 px-4 py-4 text-xs text-muted-foreground"
        >
            if let Some(s) = &loaded {
                if let Some((month, net)) = &s.latest {
                    <span>
                        (month_label(month))
                        " "
                        <span class="font-medium text-foreground tabular-nums">
                            (inr(*net))
                        </span>
                    </span>
                }
                <span>
                    (&s.year)
                    " "
                    <span class="font-medium text-foreground tabular-nums">
                        (inr(s.this_year))
                    </span>
                </span>
                <span>
                    "Avg rent "
                    <span class="font-medium text-foreground tabular-nums">
                        (inr(s.avg_rent))
                    </span>
                    "/mo"
                </span>
            }
        </div>
    </footer>
})
}

// ---------------------------------------------------------------------------
// Monthly tab
// ---------------------------------------------------------------------------

/// `5th Mar`.
fn day_label(day: &DayGroup) -> String {
  use chrono::Datelike;
  format!(
    "{} {}",
    ordinal(day.date.day()),
    &MONTH_NAMES[day.date.month0() as usize][..3]
  )
}

/// Payments in a month: `"3"`.
fn payments(month: &records::MonthGroup) -> String {
  let count: usize = month
    .rent
    .iter()
    .chain(&month.electricity)
    .map(|d| d.amounts.len())
    .sum();
  count.to_string()
}

/// `value` as a percentage of `max` (0–100; 0 for non-positive values).
fn share(value: i64, max: i64) -> f64 {
  if value <= 0 || max <= 0 {
    0.0
  } else {
    (value as f64 / max as f64 * 100.0).clamp(2.0, 100.0)
  }
}

#[shard]
pub async fn overview_panel(cx: &Cx, version: Signal<usize>) -> Result<impl View> {
  let viewer = require_access(cx).await?;
  let mark_pending = viewer.access.is_admin();
  let _ = version.get();
  let months = signal(cx, || MONTH_STEP);
  let shown = months.get().clamp(1, MONTHS_MAX);
  let db = &context::<AppState>(cx).db;
  let loaded = records::recent_months(db, shown).await;
  let (years, total_months) = match &loaded {
    Ok((records, total)) => (records::group_by_year(records), *total),
    Err(_) => (Vec::new(), 0),
  };
  let error = loaded.err().map(load_error);
  let shown_months = shown.min(total_months);
  let remaining = total_months - shown_months;
  let more = MONTH_STEP.min(remaining);
  // Bars under each month are relative to the largest month shown.
  let max_net = years
    .iter()
    .flat_map(|y| y.months.iter().map(|m| m.net))
    .max()
    .unwrap_or(0);

  Ok(view! {
    <div class="flex flex-col gap-6">
        if let Some(error) = &error {
            empty(
                icon_data: iconify_icon!("lucide:triangle-alert"),
                title: "Couldn't load records",
                description: Some(error.as_str()),
                attrs: attributes! { class="rounded-xl border bg-card" }
            )
        } else if years.is_empty() {
            empty(
                icon_data: iconify_icon!("lucide:inbox"),
                title: "No records yet",
                attrs: attributes! { class="rounded-xl border border-dashed bg-card/60" }
            )
        }
        for (yi, year) in years.iter().enumerate() {
            let year_open = yi == 0;
            <section
                class="overflow-hidden rounded-xl border border-border/80 bg-card shadow-xs"
            >
                <header
                    class="flex items-center gap-2 border-b bg-gradient-to-r from-secondary/60 via-muted/40 to-transparent px-4 py-3"
                >
                    icon(
                        data: iconify_icon!("lucide:calendar-range"),
                        attrs: attributes! { class="size-4 text-muted-foreground" }
                    )
                    <h2 class="text-base font-semibold tracking-tight">(year.year)</h2>
                </header>
                accordion(
                    attrs: attributes! { class="px-4" },
                    for (mi, month) in year.months.iter().enumerate() {
                        let open = year_open && mi == 0;
                        let has_electricity = month.electricity_total > 0;
                        accordion_item(
                            attrs: attributes! {
                                open=(open.then_some(""))
                                id=(format!("month-{}", month.key))
                            },
                            accordion_trigger(
                                attrs: attributes! { class="py-3 hover:text-foreground" },
                                <div class="flex min-w-0 flex-1 items-center gap-3">
                                    <span
                                        class=(topcoat::view::class!(
                                            "flex size-10 shrink-0 flex-col items-center justify-center rounded-lg text-[10px] leading-none font-semibold tracking-wide uppercase",
                                            if open {
                                                "brand-gradient text-primary-foreground shadow-sm"
                                            } else {
                                                "bg-secondary/70 text-secondary-foreground"
                                            },
                                        ))
                                    >
                                        (&month.name[..3])
                                    </span>
                                    <div class="flex min-w-0 flex-1 flex-col gap-1.5">
                                        <div class="flex items-baseline justify-between gap-3">
                                            <span class="flex min-w-0 items-baseline gap-2">
                                                <span
                                                    class=(if open {
                                                        "font-semibold text-foreground"
                                                    } else {
                                                        "font-medium text-foreground"
                                                    })
                                                >
                                                    (month.name)
                                                </span>
                                                <span class="text-xs text-muted-foreground">
                                                    (payments(month))
                                                    " paid"
                                                </span>
                                                if has_electricity {
                                                    icon(
                                                        data: iconify_icon!("lucide:zap"),
                                                        attrs: attributes! {
                                                            class="size-3.5 self-center text-amber-600 dark:text-amber-400"
                                                        }
                                                    )
                                                }
                                            </span>
                                            <span
                                                class="text-sm font-semibold text-foreground tabular-nums"
                                            >
                                                (inr(month.net))
                                            </span>
                                        </div>
                                        <div class="h-1.5 overflow-hidden rounded-full bg-muted">
                                            <div
                                                class=(if open {
                                                    "brand-gradient h-full rounded-full"
                                                } else {
                                                    "h-full rounded-full bg-primary/45"
                                                })
                                                style=(format!("width: {:.1}%", share(month.net, max_net)))
                                            ></div>
                                        </div>
                                    </div>
                                </div>
                            )
                            accordion_content(
                                attrs: attributes! { class="sm:pl-13" },
                                if has_electricity {
                                    <div class="grid gap-3 sm:grid-cols-2">
                                        month_column(
                                            title: Some("Rent"),
                                            total: month.rent_total,
                                            days: &month.rent,
                                            electricity: false,
                                            mark_pending: mark_pending
                                        )
                                        month_column(
                                            title: Some("Electricity"),
                                            total: month.electricity_total,
                                            days: &month.electricity,
                                            electricity: true,
                                            mark_pending: mark_pending
                                        )
                                    </div>
                                } else {
                                    month_column(
                                        title: None,
                                        total: month.rent_total,
                                        days: &month.rent,
                                        electricity: false,
                                        mark_pending: mark_pending
                                    )
                                }
                            )
                        )
                    }
                )
                <div
                    class="flex items-center justify-between gap-3 border-t bg-muted/30 px-4 py-2.5 text-sm"
                >
                    <span class="text-muted-foreground">"Total"</span>
                    <span class="font-semibold tabular-nums">(inr(year.net))</span>
                </div>
            </section>
        }
        if remaining > 0 {
            <div
                class="flex flex-col items-center gap-3 sm:flex-row sm:justify-between"
            >
                <p class="text-xs text-muted-foreground">
                    (shown_months)
                    " of "
                    (total_months)
                    " months"
                </p>
                <div class="flex items-center gap-2">
                    button(
                        variant: ButtonVariant::Outline,
                        attrs: attributes! {
                            type="button"
                            class="gap-2"
                            @click=$(|_e: Event| months.set(months.get() + MONTH_STEP))
                        },
                        icon(
                            data: iconify_icon!("lucide:chevrons-down"),
                            attrs: attributes! { class="size-4" }
                        )
                        "Show "
                        (more)
                        " more"
                    )
                    button(
                        variant: ButtonVariant::Ghost,
                        attrs: attributes! {
                            type="button"
                            @click=$(|_e: Event| months.set(MONTHS_MAX))
                        },
                        "Show all"
                    )
                </div>
            </div>
        }
    </div>
})
}

/// Payments by date for an open month. With a `title` (months that have
/// electricity bills) it is a labelled card; without, just the list.
#[topcoat::view::component]
async fn month_column(
  cx: &Cx,
  title: Option<&str>,
  total: i64,
  days: &[DayGroup],
  electricity: bool,
  mark_pending: bool,
) -> Result<impl View> {
  let (tone, glyph) = if electricity {
    (
      "bg-amber-500/10 text-amber-700 dark:text-amber-400",
      iconify_icon!("lucide:zap"),
    )
  } else {
    (
      "bg-sky-500/10 text-sky-700 dark:text-sky-400",
      iconify_icon!("lucide:house"),
    )
  };
  Ok(view! {
    <div
        class=(if title.is_some() {
            "flex flex-col gap-2 rounded-lg border bg-background/60 p-3"
        } else {
            "flex flex-col"
        })
    >
        if let Some(title) = title {
            <div class="flex items-center justify-between gap-2">
                <span
                    class="flex items-center gap-2 text-sm font-medium text-foreground"
                >
                    <span
                        class=(topcoat::view::class!(
                            "inline-flex size-6 items-center justify-center rounded-md",
                            tone,
                        ))
                    >
                        icon(data: glyph, attrs: attributes! { class="size-3.5" })
                    </span>
                    (title)
                </span>
                <span class="text-sm font-semibold text-foreground tabular-nums">
                    (inr(total))
                </span>
            </div>
        }
        <ul class="flex flex-col divide-y divide-border/60">
            for day in days {
                <li class="flex items-center justify-between gap-3 py-1.5 text-sm">
                    <span class="text-muted-foreground">(day_label(day))</span>
                    <span
                        class="flex flex-wrap justify-end gap-x-1.5 text-foreground tabular-nums"
                    >
                        for (i, (amount, pending)) in day.amounts.iter().enumerate() {
                            if i > 0 {
                                <span class="text-muted-foreground">"+"</span>
                            }
                            if *pending && mark_pending {
                                <span class=(PENDING_MARK) title="Awaiting approval">
                                    (inr((*amount).into()))
                                </span>
                            } else {
                                <span>(inr((*amount).into()))</span>
                            }
                        }
                    </span>
                </li>
            }
        </ul>
    </div>
})
}

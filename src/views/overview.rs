//! Monthly tab and the summary tiles.
//!
//! - [`summary_tiles`]: four headline numbers above the tabs.
//! - [`overview_panel`]: years → months (accordion) → payments by date, for the
//!   most recent months; "Show more" grows the window on the server (the shard
//!   re-renders with the new `months` value, no client-side data handling).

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

fn load_error(e: impl std::fmt::Display) -> String {
  eprintln!("loading records failed: {e}");
  "Database error, try again.".to_owned()
}

// ---------------------------------------------------------------------------
// Summary tiles
// ---------------------------------------------------------------------------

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
  let db = &context::<AppState>(cx).db;
  let totals = records::monthly_totals(db).await;
  let pending = if viewer.access.is_admin() {
    records::pending_count(db).await.unwrap_or(0)
  } else {
    0
  };

  let tiles = match &totals {
    Ok(totals) => {
      let year = today().format("%Y").to_string();
      let this_year: i64 = totals
        .iter()
        .filter(|t| t.month.starts_with(&year))
        .map(records::MonthTotal::net)
        .sum();
      let last = totals.last();
      let recent: Vec<_> = totals.iter().rev().take(12).collect();
      let avg_rent = if recent.is_empty() {
        0
      } else {
        recent.iter().map(|t| t.rent).sum::<i64>() / recent.len() as i64
      };
      let electricity_year: i64 = totals
        .iter()
        .filter(|t| t.month.starts_with(&year))
        .map(|t| t.electricity)
        .sum();
      vec![
        Tile {
          label: "Latest month",
          value: last.map_or_else(|| inr(0), |t| inr(t.net())),
          hint: last.map_or_else(|| "No records yet".to_owned(), |t| month_label(&t.month)),
          glyph: iconify_icon!("lucide:calendar-check"),
          tone: "bg-primary/10 text-primary",
        },
        Tile {
          label: "This year",
          value: inr(this_year),
          hint: format!("Net for {year}"),
          glyph: iconify_icon!("lucide:wallet"),
          tone: "bg-emerald-500/10 text-emerald-700 dark:text-emerald-400",
        },
        Tile {
          label: "Average rent",
          value: inr(avg_rent),
          hint: format!("Per month, last {} months", recent.len()),
          glyph: iconify_icon!("lucide:trending-up"),
          tone: "bg-sky-500/10 text-sky-700 dark:text-sky-400",
        },
        if pending > 0 {
          Tile {
            label: "Awaiting approval",
            value: pending.to_string(),
            hint: "See the Records tab".to_owned(),
            glyph: iconify_icon!("lucide:hourglass"),
            tone: "bg-amber-500/15 text-amber-700 dark:text-amber-400",
          }
        } else {
          Tile {
            label: "Electricity",
            value: inr(electricity_year),
            hint: format!("Bills paid in {year}"),
            glyph: iconify_icon!("lucide:zap"),
            tone: "bg-amber-500/15 text-amber-700 dark:text-amber-400",
          }
        },
      ]
    }
    Err(_) => Vec::new(),
  };
  let error = totals.err().map(load_error);

  Ok(view! {
    <section
        class="rise grid grid-cols-2 gap-3 lg:grid-cols-4"
        style="animation-delay: 40ms"
    >
        if let Some(error) = &error {
            <p class="col-span-full text-sm text-destructive">(error)</p>
        }
        for tile in tiles {
            <div
                class="flex flex-col gap-3 rounded-xl border border-border/80 bg-card/80 p-4 shadow-xs backdrop-blur"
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

fn amounts_label(day: &DayGroup) -> String {
  day
    .amounts
    .iter()
    .map(|a| inr((*a).into()))
    .collect::<Vec<_>>()
    .join(" + ")
}

#[shard]
pub async fn overview_panel(cx: &Cx, version: Signal<usize>) -> Result<impl View> {
  require_access(cx).await?;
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
  let shown_net: i64 = years.iter().map(|y| y.net).sum();
  let more = MONTH_STEP.min(remaining);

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
                description: Some(
                    "Payments show up here month by month once they are added.",
                ),
                attrs: attributes! { class="rounded-xl border border-dashed bg-card/60" }
            )
        }
        for (yi, year) in years.iter().enumerate() {
            let year_open = yi == 0;
            <section
                class="overflow-hidden rounded-xl border border-border/80 bg-card shadow-xs"
            >
                <header
                    class="flex items-center justify-between gap-3 border-b bg-muted/40 px-4 py-3"
                >
                    <div class="flex items-center gap-2">
                        icon(
                            data: iconify_icon!("lucide:calendar-range"),
                            attrs: attributes! { class="size-4 text-muted-foreground" }
                        )
                        <h2 class="text-base font-semibold tracking-tight">
                            (year.year)
                        </h2>
                    </div>
                    <div class="flex items-baseline gap-2 text-sm">
                        <span class="text-muted-foreground">"Net"</span>
                        <span class="font-semibold tabular-nums">(inr(year.net))</span>
                    </div>
                </header>
                accordion(
                    attrs: attributes! { class="px-4" },
                    for (mi, month) in year.months.iter().enumerate() {
                        let open = year_open && mi == 0;
                        let is_latest = open;
                        accordion_item(
                            attrs: attributes! {
                                open=(open.then_some(""))
                                id=(format!("month-{}", month.key))
                            },
                            accordion_trigger(
                                attrs: attributes! { class="py-3.5 hover:text-foreground" },
                                <div
                                    class="flex flex-1 flex-wrap items-center justify-between gap-x-4 gap-y-1"
                                >
                                    <span class="flex items-center gap-2">
                                        <span
                                            class=(if is_latest {
                                                "font-semibold text-foreground"
                                            } else {
                                                "font-medium"
                                            })
                                        >
                                            (month.name)
                                        </span>
                                        if is_latest {
                                            <span
                                                class="rounded-full bg-primary/10 px-2 py-0.5 text-[11px] font-medium text-primary"
                                            >
                                                "Latest"
                                            </span>
                                        }
                                    </span>
                                    <span
                                        class="flex items-center gap-3 text-xs text-muted-foreground"
                                    >
                                        <span class="hidden items-center gap-1 sm:inline-flex">
                                            icon(
                                                data: iconify_icon!("lucide:house"),
                                                attrs: attributes! { class="size-3.5 text-sky-600 dark:text-sky-400" }
                                            )
                                            (inr(month.rent_total))
                                        </span>
                                        if month.electricity_total > 0 {
                                            <span class="hidden items-center gap-1 sm:inline-flex">
                                                icon(
                                                    data: iconify_icon!("lucide:zap"),
                                                    attrs: attributes! { class="size-3.5 text-amber-600 dark:text-amber-400" }
                                                )
                                                (inr(month.electricity_total))
                                            </span>
                                        }
                                        <span
                                            class="text-sm font-semibold text-foreground tabular-nums"
                                        >
                                            (inr(month.net))
                                        </span>
                                    </span>
                                </div>
                            )
                            accordion_content(
                                <div class="grid gap-3 sm:grid-cols-2">
                                    month_column(
                                        title: "Rent",
                                        total: month.rent_total,
                                        days: &month.rent,
                                        electricity: false
                                    )
                                    month_column(
                                        title: "Electricity",
                                        total: month.electricity_total,
                                        days: &month.electricity,
                                        electricity: true
                                    )
                                </div>
                            )
                        )
                    }
                )
            </section>
        }
        if !years.is_empty() {
            <div
                class="flex flex-col items-center gap-3 rounded-xl border border-dashed bg-card/50 px-4 py-4 sm:flex-row sm:justify-between"
            >
                <p class="text-sm text-muted-foreground">
                    "Showing "
                    <span class="font-medium text-foreground">(shown_months)</span>
                    " of "
                    <span class="font-medium text-foreground">(total_months)</span>
                    " months · net "
                    <span class="font-medium text-foreground tabular-nums">
                        (inr(shown_net))
                    </span>
                </p>
                if remaining > 0 {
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
                }
            </div>
        }
    </div>
})
}

/// One side of an open month: rent or electricity payments by date.
#[topcoat::view::component]
async fn month_column(
  cx: &Cx,
  title: &str,
  total: i64,
  days: &[DayGroup],
  electricity: bool,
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
    <div class="flex flex-col gap-2 rounded-lg border bg-background/60 p-3">
        <div class="flex items-center justify-between gap-2">
            <span class="flex items-center gap-2 text-sm font-medium text-foreground">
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
        if days.is_empty() {
            <p class="text-xs text-muted-foreground">"Nothing this month"</p>
        } else {
            <ul class="flex flex-col divide-y divide-border/60">
                for day in days {
                    <li class="flex items-center justify-between gap-3 py-1.5 text-sm">
                        <span class="text-muted-foreground">(day_label(day))</span>
                        <span class="text-foreground tabular-nums">
                            (amounts_label(day))
                        </span>
                    </li>
                }
            </ul>
        }
    </div>
})
}

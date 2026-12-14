//! Trends tab: monthly rent, monthly electricity and yearly totals.
//!
//! One measure per chart (no dual axes). The range buttons set a signal the
//! shard reads on the server, so changing it re-renders the charts there.

use std::collections::BTreeMap;

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, shard, signal},
  view::{View, attributes, view},
};

use crate::components::charts::{Bar, bar_chart};
use crate::components::empty::empty;
use crate::components::table::{
  table, table_body, table_cell, table_head, table_header, table_row,
};
use crate::features::auth::require_access;
use crate::features::records::{self, MONTH_NAMES, MonthTotal, inr, month_label, parse_month};
use crate::state::AppState;

/// Range choices: months shown (0 = all) and label.
const RANGES: [(usize, &str); 3] = [(12, "12 months"), (24, "2 years"), (0, "All")];

const RANGE_BUTTON: &str = "inline-flex cursor-pointer items-center rounded-md px-3 py-1 text-xs \
  font-medium text-muted-foreground transition-colors outline-none hover:text-foreground \
  focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-pressed:bg-background \
  aria-pressed:text-foreground aria-pressed:shadow-xs";

/// Axis label for a month bar: `Mar`, with the year on January (and on the
/// first bar, unless January follows right after) so the axis reads as a
/// timeline.
fn axis_label(month: &str, first: bool, sparse: bool, index: usize) -> String {
  let Some((year, m)) = parse_month(month) else {
    return String::new();
  };
  let short = &MONTH_NAMES[m as usize - 1][..3];
  if m == 1 || (first && m != 12) {
    format!("{short} '{:02}", year % 100)
  } else if sparse && !index.is_multiple_of(3) {
    String::new()
  } else {
    short.to_owned()
  }
}

fn month_bars(totals: &[&MonthTotal], value: impl Fn(&MonthTotal) -> i64) -> Vec<Bar> {
  let sparse = totals.len() > 18;
  totals
    .iter()
    .enumerate()
    .map(|(i, t)| Bar {
      label: if totals.len() > 36 && i % 6 != 0 {
        String::new()
      } else {
        axis_label(&t.month, i == 0, sparse, i)
      },
      title: month_label(&t.month),
      details: vec![
        format!("Rent {}", inr(t.rent)),
        format!("Electricity {}", inr(t.electricity)),
        format!("Net {}", inr(t.net())),
      ],
      value: value(t),
    })
    .collect()
}

#[shard]
pub async fn trends_panel(cx: &Cx, version: Signal<usize>) -> Result<impl View> {
  require_access(cx).await?;
  let _ = version.get();
  let range = signal(cx, || 12usize);
  let months = range.get();
  let db = &context::<AppState>(cx).db;
  let totals = records::monthly_totals(db).await;

  let (all, error) = match totals {
    Ok(t) => (t, None),
    Err(e) => {
      eprintln!("loading totals failed: {e}");
      (Vec::new(), Some("Database error, try again.".to_owned()))
    }
  };
  let window: Vec<MonthTotal> = if months == 0 {
    all.clone()
  } else {
    all[all.len().saturating_sub(months)..].to_vec()
  };
  let window_refs: Vec<&MonthTotal> = window.iter().collect();
  let rent_bars = month_bars(&window_refs, |t| t.rent);
  let electricity_bars = month_bars(&window_refs, |t| t.electricity);
  drop(window_refs);

  let mut years: BTreeMap<i32, (i64, i64, usize)> = BTreeMap::new();
  for t in &all {
    if let Some((year, _)) = parse_month(&t.month) {
      let e = years.entry(year).or_default();
      e.0 += t.rent;
      e.1 += t.electricity;
      e.2 += 1;
    }
  }
  let year_bars: Vec<Bar> = years
    .iter()
    .map(|(year, (rent, electricity, _))| Bar {
      label: year.to_string(),
      title: year.to_string(),
      details: vec![
        format!("Rent {}", inr(*rent)),
        format!("Electricity {}", inr(*electricity)),
      ],
      value: rent - electricity,
    })
    .collect();
  let year_rows: Vec<(i32, i64, i64, usize)> = years
    .iter()
    .rev()
    .map(|(y, (r, e, n))| (*y, *r, *e, *n))
    .collect();

  let window_rent: i64 = window.iter().map(|t| t.rent).sum();
  let window_electricity: i64 = window.iter().map(|t| t.electricity).sum();
  let peak = window
    .iter()
    .max_by_key(|t| t.rent)
    .map(|t| (month_label(&t.month), t.rent));

  Ok(view! {
    <div class="flex flex-col gap-5">
        <div class="flex flex-wrap items-center justify-between gap-3">
            <p class="text-sm text-muted-foreground">
                if window.is_empty() {
                    "No data yet."
                } else {
                    "Rent "
                    <span class="font-medium text-foreground tabular-nums">
                        (inr(window_rent))
                    </span>
                    " · electricity "
                    <span class="font-medium text-foreground tabular-nums">
                        (inr(window_electricity))
                    </span>
                    " over "
                    (window.len())
                    " months"
                }
            </p>
            <div
                class="inline-flex items-center gap-1 rounded-lg border bg-muted/60 p-1"
                role="group"
                aria-label="Range"
            >
                for (value, text) in RANGES {
                    <button
                        type="button"
                        class=(RANGE_BUTTON)
                        :aria-pressed=$(if range.get() == value {
                            "true"
                        } else {
                            "false"
                        })
                        @click=$(|_e: Event| range.set(value))
                    >
                        (text)
                    </button>
                }
            </div>
        </div>

        if let Some(error) = &error {
            empty(
                icon_data: iconify_icon!("lucide:triangle-alert"),
                title: "Couldn't load trends",
                description: Some(error.as_str()),
                attrs: attributes! { class="rounded-xl border bg-card" }
            )
        } else if window.is_empty() {
            empty(
                icon_data: iconify_icon!("lucide:chart-column-big"),
                title: "Nothing to chart yet",
                description: Some("Charts appear once records are added."),
                attrs: attributes! { class="rounded-xl border border-dashed bg-card/60" }
            )
        } else {
            <section
                class="flex flex-col gap-4 rounded-xl border bg-card p-4 shadow-xs sm:p-5"
            >
                <div class="flex flex-wrap items-start justify-between gap-2">
                    <div class="flex items-center gap-2">
                        <span
                            class="inline-flex size-7 items-center justify-center rounded-lg bg-sky-500/10 text-sky-700 dark:text-sky-400"
                        >
                            icon(
                                data: iconify_icon!("lucide:house"),
                                attrs: attributes! { class="size-4" }
                            )
                        </span>
                        <div>
                            <h3 class="text-sm font-semibold">
                                "Rent received per month"
                            </h3>
                            <p class="text-xs text-muted-foreground">
                                "By the month the payment is for"
                            </p>
                        </div>
                    </div>
                    if let Some((label, amount)) = &peak {
                        <span
                            class="rounded-full border bg-background px-2.5 py-1 text-xs text-muted-foreground"
                        >
                            "Highest: "
                            <span class="font-medium text-foreground">
                                (inr(*amount))
                            </span>
                            " in "
                            (label)
                        </span>
                    }
                </div>
                bar_chart(bars: &rent_bars, bar_class: "bg-primary")
            </section>

            <div class="grid gap-5 lg:grid-cols-2">
                <section
                    class="flex flex-col gap-4 rounded-xl border bg-card p-4 shadow-xs sm:p-5"
                >
                    <div class="flex items-center gap-2">
                        <span
                            class="inline-flex size-7 items-center justify-center rounded-lg bg-amber-500/15 text-amber-700 dark:text-amber-400"
                        >
                            icon(
                                data: iconify_icon!("lucide:zap"),
                                attrs: attributes! { class="size-4" }
                            )
                        </span>
                        <div>
                            <h3 class="text-sm font-semibold">
                                "Electricity bills per month"
                            </h3>
                            <p class="text-xs text-muted-foreground">
                                "Paid out of the rent"
                            </p>
                        </div>
                    </div>
                    bar_chart(
                        bars: &electricity_bars,
                        bar_class: "bg-amber-500 dark:bg-amber-400",
                        height_class: "h-40".to_owned()
                    )
                </section>
                <section
                    class="flex flex-col gap-4 rounded-xl border bg-card p-4 shadow-xs sm:p-5"
                >
                    <div class="flex items-center gap-2">
                        <span
                            class="inline-flex size-7 items-center justify-center rounded-lg bg-emerald-500/10 text-emerald-700 dark:text-emerald-400"
                        >
                            icon(
                                data: iconify_icon!("lucide:calendar-range"),
                                attrs: attributes! { class="size-4" }
                            )
                        </span>
                        <div>
                            <h3 class="text-sm font-semibold">"Net per year"</h3>
                            <p class="text-xs text-muted-foreground">
                                "Rent minus electricity, all years"
                            </p>
                        </div>
                    </div>
                    bar_chart(
                        bars: &year_bars,
                        bar_class: "bg-emerald-600 dark:bg-emerald-500",
                        height_class: "h-40".to_owned()
                    )
                </section>
            </div>

            <section class="overflow-hidden rounded-xl border bg-card shadow-xs">
                table(
                    table_header(
                        table_row(
                            table_head("Year")
                            table_head(
                                attrs: attributes! { class="text-right" },
                                "Months"
                            )
                            table_head(
                                attrs: attributes! { class="text-right" },
                                "Rent"
                            )
                            table_head(
                                attrs: attributes! { class="text-right" },
                                "Electricity"
                            )
                            table_head(attrs: attributes! { class="text-right" }, "Net")
                        )
                    )
                    table_body(
                        for (year, rent, electricity, count) in &year_rows {
                            table_row(
                                table_cell(
                                    attrs: attributes! { class="font-medium" },
                                    (year)
                                )
                                table_cell(
                                    attrs: attributes! { class="text-right tabular-nums" },
                                    (count)
                                )
                                table_cell(
                                    attrs: attributes! { class="text-right tabular-nums" },
                                    (inr(*rent))
                                )
                                table_cell(
                                    attrs: attributes! { class="text-right tabular-nums" },
                                    (inr(*electricity))
                                )
                                table_cell(
                                    attrs: attributes! { class="text-right font-semibold tabular-nums" },
                                    (inr(rent - electricity))
                                )
                            )
                        }
                    )
                )
            </section>
        }
    </div>
})
}

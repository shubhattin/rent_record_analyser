//! Trends tab: net, rent and electricity per month, and yearly totals.
//!
//! One measure per chart (no dual axes). The chart and range buttons set signals
//! the shard reads on the server, so changing one re-renders the charts there.
//! The range applies to the stats and the monthly charts; the yearly ones always
//! cover everything.

use std::collections::BTreeMap;

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{IconData, icon, iconify::iconify_icon},
  runtime::{Event, Signal, shard, signal},
  view::{View, attributes, component, view},
};

use crate::components::charts::{Bar, bar_chart};
use crate::components::empty::empty;
use crate::components::segments::{SEGMENT, SEGMENTS, segments};
use crate::components::table::{
  table, table_body, table_cell, table_head, table_header, table_row,
};
use crate::features::auth::require_access;
use crate::features::records::{self, MONTH_NAMES, MonthTotal, inr, month_label, parse_month};
use crate::state::AppState;
use crate::views::overview::{Figure, figure, percent_of};

/// Range choices: months shown (0 = all) and label.
const RANGES: [(usize, &str); 4] = [
  (6, "6 months"),
  (12, "12 months"),
  (24, "2 years"),
  (0, "All"),
];

/// Which charts to show; anything else counts as `all`.
const METRICS: [(&str, &str); 4] = [
  ("all", "All"),
  ("net", "Net"),
  ("rent", "Rent"),
  ("electricity", "Electricity"),
];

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

fn month_bars(totals: &[MonthTotal], value: impl Fn(&MonthTotal) -> i64) -> Vec<Bar> {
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

/// Numbers for the months in the selected range.
#[derive(Debug, PartialEq, Eq)]
struct RangeStats {
  months: usize,
  net: i64,
  avg: i64,
  /// Month and its net; the latest one on a tie.
  best: (String, i64),
  lowest: (String, i64),
  rent: i64,
  electricity: i64,
}

impl RangeStats {
  /// `None` without months. `window` is oldest first.
  fn new(window: &[MonthTotal]) -> Option<Self> {
    let entry = |t: &MonthTotal| (t.month.clone(), t.net());
    let net: i64 = window.iter().map(MonthTotal::net).sum();
    Some(Self {
      months: window.len(),
      net,
      best: window.iter().max_by_key(|t| t.net()).map(entry)?,
      lowest: window.iter().rev().min_by_key(|t| t.net()).map(entry)?,
      avg: net / window.len() as i64,
      rent: window.iter().map(|t| t.rent).sum(),
      electricity: window.iter().map(|t| t.electricity).sum(),
    })
  }

  fn figures(&self) -> [Figure; 5] {
    let plain = "text-foreground";
    [
      Figure {
        label: "Range net",
        value: inr(self.net),
        hint: if self.months == 1 {
          "1 month".to_owned()
        } else {
          format!("{} months", self.months)
        },
        tone: plain,
      },
      Figure {
        label: "Range avg / month",
        value: inr(self.avg),
        hint: "Net".to_owned(),
        tone: plain,
      },
      Figure {
        label: "Best month",
        value: inr(self.best.1),
        hint: month_label(&self.best.0),
        tone: "text-emerald-700 dark:text-emerald-400",
      },
      Figure {
        label: "Lowest month",
        value: inr(self.lowest.1),
        hint: month_label(&self.lowest.0),
        tone: plain,
      },
      Figure {
        label: "Electricity total",
        value: inr(self.electricity),
        hint: percent_of(self.electricity, self.rent).map_or_else(
          || "No rent in range".to_owned(),
          |pct| format!("{pct} of rent"),
        ),
        tone: plain,
      },
    ]
  }
}

/// A chart with its heading.
#[component]
async fn chart_card(
  cx: &Cx,
  title: &str,
  glyph: IconData,
  /// Colours of the icon tile.
  tone: &str,
  /// Small remark beside the title.
  note: Option<String>,
  bars: &[Bar],
  bar_class: &str,
  height_class: &str,
) -> Result<impl View> {
  Ok(view! {
    <section
        class="flex min-w-0 flex-col gap-4 rounded-xl border bg-card p-4 shadow-xs sm:p-5"
    >
        <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="flex items-center gap-2">
                <span
                    class=(topcoat::view::class!(
                        "inline-flex size-7 items-center justify-center rounded-lg",
                        tone,
                    ))
                >
                    icon(data: glyph, attrs: attributes! { class="size-4" })
                </span>
                <h3 class="text-sm font-semibold">(title)</h3>
            </div>
            if let Some(note) = &note {
                <span
                    class="rounded-full border bg-background px-2.5 py-1 text-xs text-muted-foreground tabular-nums"
                >
                    (note)
                </span>
            }
        </div>
        bar_chart(
            bars: bars,
            bar_class: bar_class,
            height_class: height_class.to_owned()
        )
    </section>
})
}

#[shard]
pub async fn trends_panel(cx: &Cx, version: Signal<usize>) -> Result<impl View> {
  require_access(cx).await?;
  let _ = version.get();
  let range = signal(cx, || 12usize);
  let months = range.get();
  let metric = signal(cx, || "all".to_owned());
  let focus = metric.get();
  let focused = |name: &str| focus == name;
  let show_all = !METRICS[1..].iter().any(|(name, _)| focused(name));
  let show_net = show_all || focused("net");
  let show_rent = show_all || focused("rent");
  let show_electricity = show_all || focused("electricity");
  let db = &context::<AppState>(cx).db;
  let totals = records::monthly_totals(db).await;

  let (all, error) = match totals {
    Ok(t) => (t, None),
    Err(e) => {
      eprintln!("loading totals failed: {e}");
      (Vec::new(), Some("Database error, try again.".to_owned()))
    }
  };
  let window = if months == 0 {
    &all[..]
  } else {
    &all[all.len().saturating_sub(months)..]
  };
  let net_bars = month_bars(window, MonthTotal::net);
  let rent_bars = month_bars(window, |t| t.rent);
  let electricity_bars = month_bars(window, |t| t.electricity);
  let figures = RangeStats::new(window).map(|s| s.figures());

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

  let rent_note = window
    .iter()
    .max_by_key(|t| t.rent)
    .map(|t| format!("Highest: {} in {}", inr(t.rent), month_label(&t.month)));
  // The chart has no bars below zero.
  let net_note = match window.iter().filter(|t| t.net() < 0).count() {
    0 => None,
    1 => Some("1 month below zero (no bar)".to_owned()),
    n => Some(format!("{n} months below zero (no bars)")),
  };
  // Side by side when both are shown.
  let pair = if show_all {
    "grid gap-5 lg:grid-cols-2"
  } else {
    "grid gap-5"
  };

  Ok(view! {
    <div class="flex flex-col gap-5">
        <div class="flex flex-wrap items-center justify-between gap-3">
            segments(label: "Chart", options: &METRICS, value: &metric)
            <div class=(SEGMENTS) role="group" aria-label="Range">
                for (value, text) in RANGES {
                    <button
                        type="button"
                        class=(SEGMENT)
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
        } else if all.is_empty() {
            empty(
                icon_data: iconify_icon!("lucide:chart-column-big"),
                title: "Nothing to chart yet",
                attrs: attributes! { class="rounded-xl border border-dashed bg-card/60" }
            )
        } else {
            if let Some(figures) = &figures {
                <dl
                    class="grid grid-cols-2 gap-x-4 gap-y-3 rounded-xl border bg-card p-4 shadow-xs sm:grid-cols-3 lg:grid-cols-5"
                >
                    for item in figures {
                        figure(figure: item)
                    }
                </dl>
            }
            if show_net {
                chart_card(
                    title: "Net per month",
                    glyph: iconify_icon!("lucide:wallet"),
                    tone: "bg-emerald-500/10 text-emerald-700 dark:text-emerald-400",
                    note: net_note,
                    bars: &net_bars,
                    bar_class: "bg-emerald-600 dark:bg-emerald-500",
                    height_class: "h-56"
                )
            }
            if show_rent {
                chart_card(
                    title: "Rent received per month",
                    glyph: iconify_icon!("lucide:house"),
                    tone: "bg-sky-500/10 text-sky-700 dark:text-sky-400",
                    note: rent_note,
                    bars: &rent_bars,
                    bar_class: "bg-primary",
                    height_class: "h-56"
                )
            }
            <div class=(pair)>
                if show_electricity {
                    chart_card(
                        title: "Electricity bills per month",
                        glyph: iconify_icon!("lucide:zap"),
                        tone: "bg-amber-500/15 text-amber-700 dark:text-amber-400",
                        note: None,
                        bars: &electricity_bars,
                        bar_class: "bg-amber-500 dark:bg-amber-400",
                        height_class: if show_all { "h-40" } else { "h-56" }
                    )
                }
                chart_card(
                    title: "Net per year",
                    glyph: iconify_icon!("lucide:calendar-range"),
                    tone: "bg-emerald-500/10 text-emerald-700 dark:text-emerald-400",
                    note: None,
                    bars: &year_bars,
                    bar_class: "bg-emerald-600 dark:bg-emerald-500",
                    height_class: "h-40"
                )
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

#[cfg(test)]
mod tests {
  use super::*;

  fn total(month: &str, rent: i64, electricity: i64) -> MonthTotal {
    MonthTotal {
      month: month.to_owned(),
      rent,
      electricity,
    }
  }

  #[test]
  fn range_stats() {
    assert_eq!(RangeStats::new(&[]), None);
    let stats = RangeStats::new(&[
      total("2026-01", 10_000, 1_000),
      total("2026-02", 2_000, 3_000),
      total("2026-03", 8_000, 0),
    ])
    .unwrap();
    assert_eq!(
      stats,
      RangeStats {
        months: 3,
        net: 16_000,
        avg: 5_333,
        best: ("2026-01".to_owned(), 9_000),
        lowest: ("2026-02".to_owned(), -1_000),
        rent: 20_000,
        electricity: 4_000,
      }
    );
    assert_eq!(stats.figures()[4].hint, "20.0% of rent");
  }
}

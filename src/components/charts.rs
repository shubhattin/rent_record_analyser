//! A server-rendered bar chart (plain HTML/CSS, no chart library or client JS).
//!
//! Bars are flex items sized by percentage of a "nice" maximum, with recessive
//! gridlines and a hover tooltip per bar (CSS `group-hover`). Hovering one bar
//! dims the others (`.chart-bars` in styles.css). Every bar also has an
//! `aria-label`, so the values are readable without the visual.

use topcoat::{
  Result,
  context::Cx,
  view::{View, component, view},
};

use crate::features::records::inr;

/// One bar.
pub struct Bar {
  /// Axis label (`Mar`); empty to skip the label for this bar.
  pub label: String,
  /// Tooltip heading (`March 2026`).
  pub title: String,
  /// Tooltip detail lines.
  pub details: Vec<String>,
  pub value: i64,
}

/// Round `max` up to 1, 2 or 5 × a power of ten.
fn nice_max(max: i64) -> i64 {
  if max <= 0 {
    return 1;
  }
  let mut magnitude = 1i64;
  while magnitude * 10 <= max {
    magnitude *= 10;
  }
  for step in [1, 2, 5, 10] {
    if step * magnitude >= max {
      return step * magnitude;
    }
  }
  10 * magnitude
}

/// Compact rupees for axis ticks: `₹12k`, `₹1.5L`.
fn compact(value: i64) -> String {
  if value >= 100_000 {
    let lakhs = value as f64 / 100_000.0;
    if (lakhs - lakhs.round()).abs() < 0.05 {
      format!("₹{}L", lakhs.round() as i64)
    } else {
      format!("₹{lakhs:.1}L")
    }
  } else if value >= 1000 {
    let k = value as f64 / 1000.0;
    if (k - k.round()).abs() < 0.05 {
      format!("₹{}k", k.round() as i64)
    } else {
      format!("₹{k:.1}k")
    }
  } else {
    format!("₹{value}")
  }
}

/// Bar chart. `bar_class` colours the bars (e.g. `bg-primary`); negative values
/// draw as zero-height bars (their tooltip still shows the value).
#[component]
pub async fn bar_chart(
  cx: &Cx,
  bars: &[Bar],
  bar_class: &str,
  #[default(String::from("h-56"))] height_class: String,
) -> Result<impl View> {
  let max = nice_max(bars.iter().map(|b| b.value).max().unwrap_or(0));
  let ticks: Vec<(String, f64)> = (0..=4)
    .rev()
    .map(|i| {
      let v = max * i / 4;
      (compact(v), (i as f64) * 25.0)
    })
    .collect();
  let many = bars.len() > 24;

  Ok(view! {
    <div class="flex gap-2">
        <div
            class=(topcoat::view::class!(
                "relative w-11 shrink-0 text-[10px] text-muted-foreground tabular-nums",
                &height_class,
            ))
            aria-hidden="true"
        >
            for (label, pct) in &ticks {
                <span
                    class="absolute right-0 translate-y-1/2"
                    style=(format!("bottom: {pct}%"))
                >
                    (label)
                </span>
            }
        </div>
        <div class="flex min-w-0 flex-1 flex-col gap-1.5">
            <div class=(topcoat::view::class!("relative", &height_class))>
                for (_, pct) in &ticks {
                    <div
                        class="pointer-events-none absolute inset-x-0 border-t border-dashed border-border/70"
                        style=(format!("bottom: {pct}%"))
                    ></div>
                }
                <div
                    class=(topcoat::view::class!(
                        "chart-bars absolute inset-0 flex items-end",
                        if many { "gap-px" } else { "gap-1 sm:gap-1.5" },
                    ))
                    role="list"
                >
                    for bar in bars {
                        let pct = if bar.value > 0 {
                            (bar.value as f64 / max as f64 * 100.0).min(100.0)
                        } else {
                            0.0
                        };
                        let aria = format!("{}: {}", bar.title, inr(bar.value));
                        <div
                            class="chart-bar group relative flex h-full min-w-0 flex-1 items-end"
                            role="listitem"
                            tabindex="0"
                            aria-label=(aria)
                        >
                            <div
                                class=(topcoat::view::class!(
                                    "w-full rounded-t-[4px] transition-[filter] group-hover:brightness-110",
                                    bar_class,
                                ))
                                style=(format!(
                                    "height: {pct:.2}%; min-height: {}",
                                    if bar.value > 0 { "2px" } else { "0" },
                                ))
                            ></div>
                            <div
                                class="pointer-events-none absolute bottom-full left-1/2 z-20 mb-2 hidden w-max max-w-56 -translate-x-1/2 rounded-lg border bg-popover px-3 py-2 text-xs text-popover-foreground shadow-lg group-hover:block group-focus:block"
                            >
                                <p class="font-medium">(&bar.title)</p>
                                <p class="mt-0.5 text-sm font-semibold tabular-nums">
                                    (inr(bar.value))
                                </p>
                                for line in &bar.details {
                                    <p class="text-muted-foreground tabular-nums">(line)</p>
                                }
                            </div>
                        </div>
                    }
                </div>
            </div>
            <div
                class=(topcoat::view::class!(
                    "flex text-[10px] text-muted-foreground",
                    if many { "gap-px" } else { "gap-1 sm:gap-1.5" },
                ))
                aria-hidden="true"
            >
                for bar in bars {
                    <span
                        class="min-w-0 flex-1 overflow-visible text-center whitespace-nowrap"
                    >
                        (&bar.label)
                    </span>
                }
            </div>
        </div>
    </div>
})
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn nice_maxima() {
    assert_eq!(nice_max(0), 1);
    assert_eq!(nice_max(7), 10);
    assert_eq!(nice_max(12_000), 20_000);
    assert_eq!(nice_max(45_000), 50_000);
    assert_eq!(nice_max(50_000), 50_000);
    assert_eq!(nice_max(51_000), 100_000);
  }

  #[test]
  fn compact_ticks() {
    assert_eq!(compact(0), "₹0");
    assert_eq!(compact(5000), "₹5k");
    assert_eq!(compact(12_500), "₹12.5k");
    assert_eq!(compact(200_000), "₹2L");
    assert_eq!(compact(250_000), "₹2.5L");
  }
}

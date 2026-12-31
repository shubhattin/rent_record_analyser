//! Monthly tab and the summary numbers.
//!
//! - [`overview_panel`]: years → months (accordion) → payments by date, for the
//!   most recent months; "Show more" grows the window on the server (the shard
//!   re-renders with the new `months` value, no client-side data handling).
//!   Pending (unapproved) payments are underlined, for admins only.
//! - [`summary_tiles`]: occupancy, agreed rent and long-run totals (Trends tab)
//!   and, for admins and viewers only, how much of this cycle's rent is in and
//!   what is still owed ([`CollectionSummary`]), and what collectors hold back
//!   ([`HoldsSummary`]).
//! - [`summary_strip`]: compact stats in the row above the tabs (beside the add
//!   button).

use std::collections::{BTreeSet, HashMap};

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, shard, signal},
  view::{View, attributes, component, view},
};

use crate::components::accordion::{
  accordion, accordion_content, accordion_item, accordion_trigger,
};
use crate::components::button::{ButtonVariant, button};
use crate::components::empty::empty;
use crate::features::auth::{Access, require_access};
use crate::features::billing::{self, RenterLedger};
use crate::features::holds::{self, HoldsSummary};
use crate::features::lang::{day_label, month_abbr, month_label, month_name, short_month_label};
use crate::features::records::{self, DayGroup, MonthTotal, inr, today};
use crate::features::rooms::{self, RoomInfo, RoomState};
use crate::state::AppState;
use crate::{t, tr};

/// Months shown at first, and added by each "Show more".
const MONTH_STEP: usize = 4;
/// Upper bound for the client-controlled window (50 years).
const MONTHS_MAX: usize = 600;

/// Dashed amber underline marking a payment that waits for approval.
pub const PENDING_MARK: &str =
  "underline decoration-amber-500 decoration-dashed decoration-2 underline-offset-4";

fn load_error(cx: &Cx, e: impl std::fmt::Display) -> String {
  eprintln!("loading records failed: {e}");
  t!(common_db_error).resolve(cx).into_owned()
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
  let totals = records::monthly_totals(db)
    .await
    .map_err(|e| load_error(cx, e))?;
  let pending = if is_admin {
    records::pending_count(db).await.unwrap_or(0)
  } else {
    0
  };
  let year = today().format("%Y").to_string();
  let this_year = totals
    .iter()
    .filter(|t| t.month.starts_with(&year))
    .map(MonthTotal::net)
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

/// `part` as a percentage of `whole`: `4.2%`. `None` when `whole` is not positive.
pub fn percent_of(part: i64, whole: i64) -> Option<String> {
  (whole > 0).then(|| format!("{:.1}%", part as f64 / whole as f64 * 100.0))
}

/// How one billing cycle's rent is coming in, and what is owed overall.
#[derive(Debug, Default, PartialEq, Eq)]
struct CollectionSummary {
  /// Rent due for the cycle.
  cycle_expected: i64,
  /// Payments tagged to the cycle, pending ones included.
  cycle_collected: i64,
  /// The part of `cycle_collected` awaiting approval.
  cycle_pending: i64,
  /// Still to come for the cycle. Summed per renter, so one renter's extra
  /// payment does not hide what another owes.
  cycle_shortfall: i64,
  cycle_unpaid_renters: usize,
  /// `cycle_collected` as a percentage of `cycle_expected`, at most 100.
  cycle_pct: u32,
  /// Net dues of the renters who owe (opening balances and earlier months
  /// included); others' advances are not subtracted.
  total_backlog: i64,
  renters_with_backlog: usize,
  /// What renters have paid ahead.
  total_advance: i64,
  total_renters: usize,
}

impl CollectionSummary {
  /// `ledgers` must run up to `cycle_month` ([`billing::all_renter_ledgers`]).
  fn from_ledgers(ledgers: &HashMap<i32, RenterLedger>, cycle_month: &str) -> Self {
    let mut sum = Self {
      total_renters: ledgers.len(),
      ..Self::default()
    };
    for ledger in ledgers.values() {
      if ledger.balance > 0 {
        sum.total_backlog += ledger.balance;
        sum.renters_with_backlog += 1;
      } else {
        sum.total_advance -= ledger.balance;
      }
      for month in ledger.months.iter().filter(|m| m.month == cycle_month) {
        sum.cycle_expected += month.expected.max(0);
        sum.cycle_collected += month.paid;
        sum.cycle_pending += month.pending_paid;
        if month.expected > month.paid {
          sum.cycle_shortfall += month.expected - month.paid;
          sum.cycle_unpaid_renters += 1;
        }
      }
    }
    if sum.cycle_expected > 0 {
      let covered = (sum.cycle_expected - sum.cycle_shortfall).max(0);
      let pct = covered as f64 / sum.cycle_expected as f64 * 100.0;
      sum.cycle_pct = pct.round().clamp(0.0, 100.0) as u32;
    }
    sum
  }
}

struct Tile {
  label: String,
  value: String,
  hint: String,
  glyph: topcoat::icon::IconData,
  tone: &'static str,
  /// Page with the details.
  href: Option<&'static str>,
}

/// Occupancy and the rent agreed with the current renters.
fn room_tiles(cx: &Cx, rooms: &[RoomInfo]) -> [Tile; 2] {
  let tr = |text: crate::features::lang::Text<'_>| text.resolve(cx).into_owned();
  let count = |state: RoomState| rooms.iter().filter(|r| r.state() == state).count();
  let occupied = count(RoomState::Occupied);
  let vacant = count(RoomState::Vacant);
  let rentable = rooms.iter().filter(|r| r.room.rentable).count();
  let agreed_rent: i64 = rooms.iter().filter_map(RoomInfo::rent).sum();
  let active_renters = rooms
    .iter()
    .flat_map(|r| r.current.iter().map(|s| s.stay.renter_id))
    .collect::<BTreeSet<i32>>()
    .len();
  [
    Tile {
      label: tr(t!(tile_occupancy)),
      value: format!("{occupied} / {rentable}"),
      hint: if vacant == 0 {
        tr(t!(tile_all_occupied))
      } else {
        tr(t!(tile_vacant, count: vacant))
      },
      glyph: iconify_icon!("lucide:door-open"),
      tone: "bg-primary/10 text-primary",
      href: Some("/rooms?view=plan"),
    },
    Tile {
      label: tr(t!(tile_agreed_rent)),
      value: inr(agreed_rent),
      hint: if active_renters == 0 {
        tr(t!(tile_no_stays))
      } else {
        tr(t!(tile_active_renters, count: active_renters))
      },
      glyph: iconify_icon!("lucide:handshake"),
      tone: "bg-sky-500/10 text-sky-700 dark:text-sky-400",
      href: Some("/rooms?view=renters"),
    },
  ]
}

/// Net over every month, and recent electricity. `totals` is oldest first.
fn total_tiles(cx: &Cx, totals: &[MonthTotal]) -> [Tile; 2] {
  let tr = |text: crate::features::lang::Text<'_>| text.resolve(cx).into_owned();
  let recent = &totals[totals.len().saturating_sub(12)..];
  let rent: i64 = recent.iter().map(|t| t.rent).sum();
  let electricity: i64 = recent.iter().map(|t| t.electricity).sum();
  [
    Tile {
      label: tr(t!(tile_lifetime_net)),
      value: inr(totals.iter().map(MonthTotal::net).sum()),
      hint: tr(t!(tile_months_recorded, count: totals.len())),
      glyph: iconify_icon!("lucide:piggy-bank"),
      tone: "bg-emerald-500/10 text-emerald-700 dark:text-emerald-400",
      href: None,
    },
    Tile {
      label: tr(t!(tile_electricity)),
      value: inr(electricity),
      hint: if electricity == 0 {
        tr(t!(tile_no_bills))
      } else {
        percent_of(electricity, rent)
          .map_or_else(|| tr(t!(tile_no_rent)), |pct| tr(t!(tile_of_rent, pct)))
      },
      glyph: iconify_icon!("lucide:zap"),
      tone: "bg-amber-500/15 text-amber-700 dark:text-amber-400",
      href: None,
    },
  ]
}

#[shard]
pub async fn summary_tiles(cx: &Cx, version: Signal<usize>) -> Result<impl View> {
  let viewer = require_access(cx).await?;
  let _ = version.get();
  let db = &context::<AppState>(cx).db;
  let mut tiles = Vec::new();
  let mut error = None;
  match rooms::rooms_overview(db).await {
    Ok(rooms) => tiles.extend(room_tiles(cx, &rooms)),
    Err(e) => error = Some(e),
  }
  match records::monthly_totals(db).await {
    Ok(totals) => tiles.extend(total_tiles(cx, &totals)),
    Err(e) => {
      eprintln!("loading records failed: {e}");
      error = Some(crate::msg!(common_db_error));
    }
  }

  // Adders must not see dues or what others hold: for them neither is even loaded.
  let show_backlog = matches!(viewer.access, Access::Admin | Access::Viewer);
  let cycle_month = records::default_month(today());
  let mut collection = None;
  let mut holds_summary = HoldsSummary::default();
  if show_backlog {
    match billing::all_renter_ledgers(db, &cycle_month).await {
      Ok(ledgers) => collection = Some(CollectionSummary::from_ledgers(&ledgers, &cycle_month)),
      Err(e) => error = Some(e),
    }
    match holds::summary(db, None, &cycle_month).await {
      Ok(summary) => holds_summary = summary,
      Err(e) => error = Some(e),
    }
  }

  Ok(view! {
    <div class="flex flex-col gap-5">
        if let Some(error) = &error {
            <p class="text-sm text-destructive" role="alert">(error)</p>
        }
        <section class="grid grid-cols-2 gap-3 lg:grid-cols-4">
            for tile in tiles {
                if let Some(href) = tile.href {
                    <a
                        href=(href)
                        class="rounded-xl transition-shadow outline-none hover:shadow-md focus-visible:ring-[3px] focus-visible:ring-ring/50"
                    >
                        tile_card(tile: &tile)
                    </a>
                } else {
                    tile_card(tile: &tile)
                }
            }
        </section>
        if let Some(collection) = &collection {
            collection_card(
                summary: collection,
                holds: &holds_summary,
                cycle_month: &cycle_month
            )
        }
    </div>
})
}

#[component]
async fn tile_card(cx: &Cx, tile: &Tile) -> Result<impl View> {
  Ok(view! {
    <div
        class="flex h-full flex-col gap-3 rounded-xl border border-border/80 bg-card p-4 shadow-xs"
    >
        <div class="flex items-center justify-between gap-2">
            <span class="text-xs font-medium text-muted-foreground">(&tile.label)</span>
            <span
                class=(topcoat::view::class!(
                    "inline-flex size-7 shrink-0 items-center justify-center rounded-lg",
                    tile.tone,
                ))
            >
                icon(data: tile.glyph.clone(), attrs: attributes! { class="size-4" })
            </span>
        </div>
        <div class="flex min-w-0 flex-col gap-0.5">
            <span class="text-xl font-semibold tracking-tight tabular-nums sm:text-2xl">
                (&tile.value)
            </span>
            <span class="truncate text-xs text-muted-foreground">(&tile.hint)</span>
        </div>
    </div>
})
}

/// A labelled figure with a line of context, in a `<dl>`.
pub struct Figure {
  pub label: String,
  pub value: String,
  pub hint: String,
  /// Colour of the value.
  pub tone: &'static str,
}

#[component]
pub async fn figure(cx: &Cx, figure: &Figure) -> Result<impl View> {
  Ok(view! {
    <div class="flex min-w-0 flex-col gap-0.5">
        <dt class="truncate text-xs text-muted-foreground">(&figure.label)</dt>
        <dd
            class=(topcoat::view::class!(
                "text-base font-semibold tabular-nums sm:text-lg",
                figure.tone,
            ))
        >
            (&figure.value)
        </dd>
        <dd class="truncate text-xs text-muted-foreground">(&figure.hint)</dd>
    </div>
})
}

fn collection_figures(cx: &Cx, s: &CollectionSummary) -> Vec<Figure> {
  let tr = |text: crate::features::lang::Text<'_>| text.resolve(cx).into_owned();
  let mut figures = vec![
    Figure {
      label: tr(t!(fig_cycle_remaining)),
      value: inr(s.cycle_shortfall),
      hint: if s.cycle_unpaid_renters == 0 {
        tr(t!(fig_all_settled))
      } else {
        tr(t!(fig_renters_pending, count: s.cycle_unpaid_renters))
      },
      tone: "text-foreground",
    },
    Figure {
      label: tr(t!(fig_backlog)),
      value: inr(s.total_backlog),
      hint: if s.renters_with_backlog == 0 {
        tr(t!(fig_no_dues))
      } else {
        tr(t!(fig_across_renters, count: s.renters_with_backlog))
      },
      tone: if s.total_backlog > 0 {
        "text-amber-700 dark:text-amber-400"
      } else {
        "text-foreground"
      },
    },
    Figure {
      label: tr(t!(fig_collected)),
      value: inr(s.cycle_collected),
      hint: if s.cycle_pending > 0 {
        tr(t!(fig_awaiting, amount: inr(s.cycle_pending)))
      } else {
        String::new()
      },
      tone: "text-foreground",
    },
  ];
  if s.total_advance > 0 {
    figures.push(Figure {
      label: tr(t!(fig_advance)),
      value: inr(s.total_advance),
      hint: tr(t!(fig_paid_ahead)),
      tone: "text-emerald-700 dark:text-emerald-400",
    });
  }
  figures
}

/// What collectors hold back and what reached the owner this cycle. Empty when
/// nothing is held.
fn hold_figures(
  cx: &Cx,
  s: &CollectionSummary,
  holds: &HoldsSummary,
  cycle_month: &str,
) -> Vec<Figure> {
  let tr = |text: crate::features::lang::Text<'_>| text.resolve(cx).into_owned();
  if holds.current_held <= 0 && holds.cycle_net_held <= 0 {
    return Vec::new();
  }
  let holding = holds.holders.iter().filter(|h| h.current_held > 0).count();
  let net = (s.cycle_collected - holds.cycle_net_held).max(0);
  vec![
    Figure {
      label: tr(t!(fig_held)),
      value: inr(holds.current_held),
      hint: if holds.cycle_net_held > 0 {
        tr(t!(
          fig_held_from,
          amount: inr(holds.cycle_net_held),
          month: short_month_label(cx, cycle_month),
        ))
      } else {
        tr(t!(fig_across_collectors, count: holding))
      },
      tone: "text-amber-700 dark:text-amber-400",
    },
    Figure {
      label: tr(t!(fig_net_owner)),
      value: inr(net),
      hint: tr(t!(fig_of_expected, amount: inr(s.cycle_expected))),
      tone: "text-emerald-700 dark:text-emerald-400",
    },
  ]
}

/// This cycle's collection and all dues. Not for adders: see [`summary_tiles`].
#[component]
async fn collection_card(
  cx: &Cx,
  summary: &CollectionSummary,
  holds: &HoldsSummary,
  cycle_month: &str,
) -> Result<impl View> {
  let month = month_label(cx, cycle_month);
  let progress = tr!(
    cx,
    collection_progress,
    collected: inr(summary.cycle_collected),
    expected: inr(summary.cycle_expected),
    pct: summary.cycle_pct,
  );
  let progress_label = tr!(cx, collection_progress_label, month: month.as_str());
  let mut figures = collection_figures(cx, summary);
  figures.extend(hold_figures(cx, summary, holds, cycle_month));
  let grid = if figures.len() == 4 {
    "grid grid-cols-2 gap-x-4 gap-y-3 sm:grid-cols-4"
  } else {
    "grid grid-cols-2 gap-x-4 gap-y-3 sm:grid-cols-3"
  };
  Ok(view! {
    <section
        class="flex flex-col gap-3 rounded-xl border border-border/80 bg-card p-4 shadow-xs"
    >
        <div class="flex items-start justify-between gap-3">
            <div class="flex flex-col gap-0.5">
                <h3 class="text-sm font-semibold">(t!(collection_title))</h3>
                <p class="text-xs text-muted-foreground">(&month)</p>
            </div>
            <a
                href="/rooms?view=renters"
                class="inline-flex shrink-0 items-center gap-1 rounded-md text-xs font-medium text-primary outline-none hover:underline focus-visible:ring-[3px] focus-visible:ring-ring/50"
            >
                (t!(collection_view_renters))
                icon(
                    data: iconify_icon!("lucide:arrow-right"),
                    attrs: attributes! { class="size-3.5" }
                )
            </a>
        </div>
        if summary.total_renters == 0 {
            <p class="text-sm text-muted-foreground">
                (t!(collection_empty.before))
                " "
                <a
                    href="/rooms?view=renters"
                    class="font-medium text-primary underline underline-offset-4"
                >
                    (t!(collection_empty.link))
                </a>
                " "
                (t!(collection_empty.after))
            </p>
        } else {
            <div class="flex flex-col gap-1.5">
                <div
                    class="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-0.5 text-sm"
                >
                    <span class="font-medium tabular-nums">(&progress)</span>
                    <span class="text-xs text-muted-foreground">(&month)</span>
                </div>
                <div
                    class="h-2 overflow-hidden rounded-full bg-muted"
                    role="progressbar"
                    aria-label=(&progress_label)
                    aria-valuemin="0"
                    aria-valuemax="100"
                    aria-valuenow=(summary.cycle_pct.to_string())
                    aria-valuetext=(&progress)
                >
                    <div
                        class="h-full rounded-full bg-emerald-600 dark:bg-emerald-500"
                        style=(format!("width: {}%", summary.cycle_pct))
                    ></div>
                </div>
            </div>
            <dl class=(grid)>
                for item in &figures {
                    figure(figure: item)
                }
            </dl>
        }
    </section>
})
}

/// One compact stat in the strip above the tabs.
struct Stat {
  label: String,
  value: String,
  tone: &'static str,
}

#[shard]
pub async fn summary_strip(cx: &Cx, version: Signal<usize>) -> Result<impl View> {
  let viewer = require_access(cx).await?;
  let _ = version.get();
  let loaded = summary(cx, viewer.access.is_admin()).await.ok();
  let mut stats = Vec::new();
  if let Some(s) = &loaded {
    stats.push(Stat {
      label: t!(strip_avg).resolve(cx).into_owned(),
      value: inr(s.avg_rent),
      tone: "text-sky-700 dark:text-sky-300",
    });
    stats.push(Stat {
      label: s.year.clone(),
      value: inr(s.this_year),
      tone: "text-emerald-700 dark:text-emerald-300",
    });
    if let Some((month, net)) = &s.latest {
      stats.push(Stat {
        label: short_month_label(cx, month),
        value: inr(*net),
        tone: "text-primary",
      });
    }
    if s.pending > 0 {
      stats.push(Stat {
        label: t!(common_pending).resolve(cx).into_owned(),
        value: s.pending.to_string(),
        tone: "text-amber-700 dark:text-amber-300",
      });
    }
  }

  Ok(view! {
    <div class="flex min-w-0 flex-1 gap-2 overflow-x-auto">
        for stat in stats {
            <div
                class="flex min-w-0 flex-1 flex-col justify-center gap-0.5 rounded-xl border border-border/80 bg-card/80 px-3 py-2 shadow-xs"
            >
                <span class="truncate text-[11px] font-medium text-muted-foreground">
                    (&stat.label)
                </span>
                <span
                    class=(topcoat::view::class!(
                        "truncate text-sm font-semibold tabular-nums sm:text-base",
                        stat.tone,
                    ))
                >
                    (&stat.value)
                </span>
            </div>
        }
    </div>
})
}

// ---------------------------------------------------------------------------
// Monthly tab
// ---------------------------------------------------------------------------

/// Payments in a month.
fn payments(month: &records::MonthGroup) -> usize {
  month
    .rent
    .iter()
    .chain(&month.electricity)
    .map(|d| d.amounts.len())
    .sum()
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
  let error = loaded.err().map(|e| load_error(cx, e));
  let load_failed = tr!(cx, overview_load_failed);
  let no_records = tr!(cx, overview_empty);
  let rent_title = tr!(cx, common_rent);
  let electricity_title = tr!(cx, common_electricity);
  let shown_months = shown.min(total_months);
  let remaining = total_months - shown_months;
  let more = MONTH_STEP.min(remaining);

  Ok(view! {
    <div class="flex flex-col gap-6">
        if let Some(error) = &error {
            empty(
                icon_data: iconify_icon!("lucide:triangle-alert"),
                title: &load_failed,
                description: Some(error.as_str()),
                attrs: attributes! { class="rounded-xl border bg-card" }
            )
        } else if years.is_empty() {
            empty(
                icon_data: iconify_icon!("lucide:inbox"),
                title: &no_records,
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
                        let number = records::parse_month(&month.key).map_or(
                            1,
                            |(_, m)| m,
                        );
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
                                        (month_abbr(cx, number))
                                    </span>
                                    <div
                                        class="flex min-w-0 flex-1 items-center justify-between gap-3"
                                    >
                                        <span class="flex min-w-0 items-center gap-2">
                                            <span
                                                class=(if open {
                                                    "font-semibold text-foreground"
                                                } else {
                                                    "font-medium text-foreground"
                                                })
                                            >
                                                (month_name(cx, number))
                                            </span>
                                            <span class="text-xs text-muted-foreground">
                                                (t!(overview_paid, count: payments(month)))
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
                                </div>
                            )
                            accordion_content(
                                attrs: attributes! { class="sm:pl-13" },
                                if has_electricity {
                                    <div class="grid gap-3 sm:grid-cols-2">
                                        month_column(
                                            title: Some(&rent_title),
                                            total: month.rent_total,
                                            days: &month.rent,
                                            electricity: false,
                                            mark_pending: mark_pending
                                        )
                                        month_column(
                                            title: Some(&electricity_title),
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
                    <span class="text-muted-foreground">(t!(common_total))</span>
                    <span class="font-semibold tabular-nums">(inr(year.net))</span>
                </div>
            </section>
        }
        if remaining > 0 {
            <div
                class="flex flex-col items-center gap-3 sm:flex-row sm:justify-between"
            >
                <p class="text-xs text-muted-foreground">
                    (t!(
                        overview_months_shown,
                        shown: shown_months,
                        total: total_months,
                    ))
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
                        (t!(common_show_more, count: more))
                    )
                    button(
                        variant: ButtonVariant::Ghost,
                        attrs: attributes! {
                            type="button"
                            @click=$(|_e: Event| months.set(MONTHS_MAX))
                        },
                        (t!(common_show_all))
                    )
                </div>
            </div>
        }
    </div>
})
}

/// Payments by date for an open month. With a `title` (months that have
/// electricity bills) it is a labelled card; without, just the list.
#[component]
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
                    <span class="text-muted-foreground">(day_label(cx, day.date))</span>
                    <span
                        class="flex flex-wrap justify-end gap-x-1.5 text-foreground tabular-nums"
                    >
                        for (i, (amount, pending)) in day.amounts.iter().enumerate() {
                            if i > 0 {
                                <span class="text-muted-foreground">"+"</span>
                            }
                            if *pending && mark_pending {
                                <span
                                    class=(PENDING_MARK)
                                    title=(t!(common_awaiting_approval))
                                >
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

#[cfg(test)]
mod tests {
  use super::*;
  use crate::features::billing::{MonthLedger, MonthStatus};
  use crate::features::lang::{Lang, plain, test_cx};

  const CYCLE: &str = "2026-12";

  /// A renter whose only billed month is the cycle; its status is not used here.
  fn ledger(renter_id: i32, opening: i64, expected: i64, paid: i64, pending: i64) -> RenterLedger {
    RenterLedger {
      renter_id,
      opening_balance: opening,
      total_charged: expected,
      total_paid: paid,
      pending_paid: pending,
      balance: opening + expected - paid,
      months: vec![MonthLedger {
        month: CYCLE.to_owned(),
        base_rent: expected,
        overridden: false,
        adjustments: 0,
        expected,
        paid,
        pending_paid: pending,
        rooms: Vec::new(),
        status: MonthStatus::Paid,
      }],
      skipped_months: Vec::new(),
      partial_months: Vec::new(),
    }
  }

  fn summarize(ledgers: impl IntoIterator<Item = RenterLedger>) -> CollectionSummary {
    let ledgers = ledgers.into_iter().map(|l| (l.renter_id, l)).collect();
    CollectionSummary::from_ledgers(&ledgers, CYCLE)
  }

  #[test]
  fn no_renters() {
    assert_eq!(summarize([]), CollectionSummary::default());
  }

  #[test]
  fn partial_collection_with_opening_dues() {
    let s = summarize([
      ledger(1, 5_000, 10_000, 10_000, 0),
      ledger(2, 0, 8_000, 4_000, 1_500),
    ]);
    assert_eq!(
      s,
      CollectionSummary {
        cycle_expected: 18_000,
        cycle_collected: 14_000,
        cycle_pending: 1_500,
        cycle_shortfall: 4_000,
        cycle_unpaid_renters: 1,
        cycle_pct: 78,
        // 5,000 from before and 4,000 of this cycle.
        total_backlog: 9_000,
        renters_with_backlog: 2,
        total_advance: 0,
        total_renters: 2,
      }
    );
  }

  #[test]
  fn earlier_months_count_in_the_backlog_only() {
    let mut l = ledger(1, 0, 6_000, 6_000, 0);
    let mut skipped = l.months[0].clone();
    skipped.month = "2026-11".to_owned();
    skipped.paid = 0;
    l.months.insert(0, skipped);
    l.total_charged += 6_000;
    l.balance += 6_000;
    let s = summarize([l]);
    assert_eq!((s.cycle_expected, s.cycle_shortfall), (6_000, 0));
    assert_eq!((s.cycle_pct, s.total_backlog), (100, 6_000));
  }

  #[test]
  fn advance_does_not_reduce_others_backlog() {
    let s = summarize([
      ledger(1, -7_000, 5_000, 5_000, 0),
      ledger(2, 3_000, 5_000, 5_000, 0),
    ]);
    assert_eq!((s.total_advance, s.total_backlog), (7_000, 3_000));
    assert_eq!(s.renters_with_backlog, 1);
    assert_eq!((s.cycle_shortfall, s.cycle_unpaid_renters), (0, 0));
  }

  #[test]
  fn overpayment_does_not_hide_a_shortfall() {
    let s = summarize([
      ledger(1, 0, 5_000, 12_000, 0),
      ledger(2, 0, 5_000, 2_000, 0),
    ]);
    assert_eq!((s.cycle_shortfall, s.cycle_unpaid_renters), (3_000, 1));
    assert_eq!((s.cycle_collected, s.cycle_pct), (14_000, 70));
    assert_eq!((s.total_backlog, s.total_advance), (3_000, 7_000));
  }

  #[test]
  fn a_waived_month_expects_nothing() {
    let s = summarize([ledger(1, 0, -2_000, 0, 0), ledger(2, 0, 4_000, 1_000, 0)]);
    assert_eq!((s.cycle_expected, s.cycle_shortfall), (4_000, 3_000));
    assert_eq!((s.cycle_pct, s.total_advance), (25, 2_000));
  }

  #[test]
  fn withheld_rent_is_not_with_the_owner() {
    let s = summarize([
      ledger(1, 0, 10_000, 10_000, 0),
      ledger(2, 0, 8_000, 6_000, 0),
    ]);
    let holds = |current_held, cycle_net_held| HoldsSummary {
      current_held,
      cycle_net_held,
      holders: vec![holds::HolderBalance {
        current_held,
        cycle_net_held,
        ..Default::default()
      }],
    };
    let texts = |h: &HoldsSummary| {
      hold_figures(&test_cx(Lang::En), &s, h, CYCLE)
        .into_iter()
        .map(|f| (f.value, plain(f.hint)))
        .collect::<Vec<_>>()
    };
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(s.cycle_shortfall, 2_000);
    assert_eq!(
      texts(&holds(3_000, 3_000)),
      [
        pair("₹3,000", "₹3,000 from Dec 2026"),
        pair("₹13,000", "Of ₹18,000 expected"),
      ]
    );
    // Held from an earlier month only.
    assert_eq!(
      texts(&holds(500, 0)),
      [
        pair("₹500", "Across 1 collector"),
        pair("₹16,000", "Of ₹18,000 expected"),
      ]
    );
    // More held than was collected.
    assert_eq!(texts(&holds(20_000, 20_000))[1].0, "₹0");
    assert!(texts(&HoldsSummary::default()).is_empty());
  }

  #[test]
  fn percentages() {
    assert_eq!(percent_of(42, 1_000).as_deref(), Some("4.2%"));
    assert_eq!(percent_of(42, 0), None);
  }
}

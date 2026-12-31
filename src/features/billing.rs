//! Renter billing: what each renter was charged, what they paid and what is
//! still owed. Nothing here is stored: a ledger is derived from the stays, their
//! rent changes, the per-month overrides and adjustments, and the linked rent
//! payments. No markup; access checks happen in the callers.
//!
//! - A stay is billed for every whole month from `billing_start_month` to
//!   `billing_end_month` (`None` = still running), both included.
//! - The rent of a month is the sum over the renter's active stays, unless an
//!   override replaces it. Signed adjustments are added on top of either.
//! - The balance is `opening balance + charged − paid`, over every payment
//!   linked to the renter whatever month it is tagged to.
//!
//! Months are `YYYY-MM`, so they compare correctly as text. They come from
//! `CHAR(7)` columns: always trim them first.

use std::collections::{BTreeSet, HashMap, HashSet};

use chrono::{Datelike, NaiveDate};
use sea_orm::{ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter};

use crate::entities::rent_data::{self, RentType};
use crate::entities::renter_adjustments::{self, AdjustmentKind};
use crate::entities::{renters, tenancies, tenancy_rent_changes, verification_requests};
use crate::features::records::parse_month;
use crate::utils::db::db_error;

/// Most months [`months_between`] returns (200 years), whatever the input.
const MONTHS_MAX: usize = 2400;

// ---------------------------------------------------------------------------
// Months
// ---------------------------------------------------------------------------

/// `(2026, 3)` → `2026-03`.
pub fn format_month(year: i32, month: u32) -> String {
  format!("{year:04}-{month:02}")
}

/// `2026-12` → `2027-01`. `None` if `ym` or the result is not a month
/// [`parse_month`] accepts.
pub fn next_month(ym: &str) -> Option<String> {
  let next = match parse_month(ym)? {
    (year, 12) => format_month(year + 1, 1),
    (year, month) => format_month(year, month + 1),
  };
  parse_month(&next).map(|_| next)
}

/// `2026-01` → `2025-12`. `None` if `ym` or the result is not a month
/// [`parse_month`] accepts.
pub fn prev_month(ym: &str) -> Option<String> {
  let prev = match parse_month(ym)? {
    (year, 1) => format_month(year - 1, 12),
    (year, month) => format_month(year, month - 1),
  };
  parse_month(&prev).map(|_| prev)
}

/// The month `date` falls in.
pub fn month_of(date: NaiveDate) -> String {
  format_month(date.year(), date.month())
}

/// Every month from `start` to `end`, both included. Empty if `end` is before
/// `start` or either is not a month.
pub fn months_between(start: &str, end: &str) -> Vec<String> {
  let (Some(first), Some(last)) = (parse_month(start), parse_month(end)) else {
    return Vec::new();
  };
  if last < first {
    return Vec::new();
  }
  let last = format_month(last.0, last.1);
  std::iter::successors(Some(format_month(first.0, first.1)), |m| next_month(m))
    .take_while(|m| *m <= last)
    .take(MONTHS_MAX)
    .collect()
}

/// Suggested last billed month for a renter moving out on `move_out`: that
/// month, or the one before when they leave on the 1st. Never before
/// `billing_start`.
pub fn default_billing_end_month(move_out: NaiveDate, billing_start: &str) -> String {
  let month = month_of(move_out);
  let end = if move_out.day() == 1 {
    prev_month(&month).unwrap_or(month)
  } else {
    month
  };
  end.max(billing_start.trim().to_owned())
}

// ---------------------------------------------------------------------------
// Stays
// ---------------------------------------------------------------------------

/// Whether `stay` is billed for `month`.
pub fn stay_active_in_month(stay: &tenancies::Model, month: &str) -> bool {
  let m = month.trim();
  stay.billing_start_month.trim() <= m
    && stay
      .billing_end_month
      .as_deref()
      .is_none_or(|end| m <= end.trim())
}

/// Monthly rent of `stay` in `month`: the latest change in effect by then, else
/// the rent the stay started with. `changes` may include other stays' changes.
pub fn effective_stay_rent(
  stay: &tenancies::Model,
  changes: &[tenancy_rent_changes::Model],
  month: &str,
) -> i32 {
  let m = month.trim();
  changes
    .iter()
    .filter(|c| c.tenancy_id == stay.id && c.effective_month.trim() <= m)
    .max_by_key(|c| (c.effective_month.trim(), c.id))
    .map_or(stay.monthly_rent, |c| c.monthly_rent)
}

// ---------------------------------------------------------------------------
// Ledger
// ---------------------------------------------------------------------------

/// How far one month is paid, going by the payments tagged to that month only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonthStatus {
  Paid,
  Partial,
  Unpaid,
  /// Nothing was due (₹0 rent, a waiver or a write-off).
  Waived,
}

impl MonthStatus {
  fn new(expected: i64, paid: i64) -> Self {
    if expected <= 0 {
      Self::Waived
    } else if paid >= expected {
      Self::Paid
    } else if paid > 0 {
      Self::Partial
    } else {
      Self::Unpaid
    }
  }

  pub fn slug(self) -> &'static str {
    match self {
      Self::Paid => "paid",
      Self::Partial => "partial",
      Self::Unpaid => "unpaid",
      Self::Waived => "waived",
    }
  }

  pub fn label(self) -> &'static str {
    match self {
      Self::Paid => "Paid",
      Self::Partial => "Partial",
      Self::Unpaid => "Unpaid",
      Self::Waived => "Waived",
    }
  }
}

/// One month of a renter's ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonthLedger {
  /// `YYYY-MM`.
  pub month: String,
  /// The override if there is one, else the rent of all active stays.
  pub base_rent: i64,
  pub overridden: bool,
  /// Sum of the signed adjustments.
  pub adjustments: i64,
  /// `base_rent + adjustments`; negative when a write-off exceeds the rent.
  pub expected: i64,
  /// Payments tagged to this month, pending ones included.
  pub paid: i64,
  /// The part of `paid` awaiting approval.
  pub pending_paid: i64,
  /// Rooms of the stays active this month, sorted.
  pub rooms: Vec<String>,
  pub status: MonthStatus,
}

/// A renter's account up to and including one month.
///
/// `balance` is the truth about what is owed. The month statuses only look at
/// payments tagged to that month, so a lump sum tagged to one month leaves the
/// others in `skipped_months` even when `balance` is 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenterLedger {
  pub renter_id: i32,
  /// Owed before tracking started (`> 0`), or advance credit (`< 0`).
  pub opening_balance: i64,
  /// Sum of `expected` over `months`.
  pub total_charged: i64,
  /// Every linked rent payment, including those tagged to months outside
  /// `months` (old dues, advances).
  pub total_paid: i64,
  /// The part of `total_paid` awaiting approval.
  pub pending_paid: i64,
  /// `opening_balance + total_charged - total_paid`: `> 0` owed, `< 0` advance.
  pub balance: i64,
  /// Months with an active stay, an override or an adjustment, oldest first.
  pub months: Vec<MonthLedger>,
  /// Months with status [`MonthStatus::Unpaid`].
  pub skipped_months: Vec<String>,
  /// Months with status [`MonthStatus::Partial`].
  pub partial_months: Vec<String>,
}

/// Total of `payments`, and the part of it that is in `pending_ids`.
fn sum_payments<'a>(
  payments: impl Iterator<Item = &'a rent_data::Model>,
  pending_ids: &HashSet<i32>,
) -> (i64, i64) {
  payments.fold((0, 0), |(paid, pending), p| {
    let amount = i64::from(p.amount);
    let waiting = if pending_ids.contains(&p.id) {
      amount
    } else {
      0
    };
    (paid + amount, pending + waiting)
  })
}

/// Derive the ledger of `renter` up to `as_of_month` (included). The slices may
/// hold other renters' rows and electricity records; those are ignored.
pub fn compute_renter_ledger(
  renter: &renters::Model,
  stays: &[tenancies::Model],
  rent_changes: &[tenancy_rent_changes::Model],
  adjustments: &[renter_adjustments::Model],
  payments: &[rent_data::Model],
  pending_ids: &HashSet<i32>,
  as_of_month: &str,
) -> RenterLedger {
  let as_of = as_of_month.trim();
  let stays: Vec<_> = stays.iter().filter(|s| s.renter_id == renter.id).collect();
  let adjustments: Vec<_> = adjustments
    .iter()
    .filter(|a| a.renter_id == renter.id && a.month.trim() <= as_of)
    .collect();
  let payments: Vec<_> = payments
    .iter()
    .filter(|p| p.rent_type == RentType::Rent && p.renter_id == Some(renter.id))
    .collect();

  let mut billed: BTreeSet<String> = adjustments
    .iter()
    .map(|a| a.month.trim().to_owned())
    .collect();
  for stay in &stays {
    let end = stay
      .billing_end_month
      .as_deref()
      .map_or(as_of, |end| end.trim().min(as_of));
    billed.extend(months_between(&stay.billing_start_month, end));
  }

  let months: Vec<MonthLedger> = billed
    .into_iter()
    .map(|month| {
      let active: Vec<_> = stays
        .iter()
        .filter(|s| stay_active_in_month(s, &month))
        .collect();
      let in_month = |kind| {
        adjustments
          .iter()
          .filter(move |a| a.kind == kind)
          .filter(|a| a.month.trim() == month)
          .map(|a| i64::from(a.amount))
      };
      let override_rent = in_month(AdjustmentKind::Override).next();
      let base_rent = override_rent.unwrap_or_else(|| {
        active
          .iter()
          .map(|s| i64::from(effective_stay_rent(s, rent_changes, &month)))
          .sum()
      });
      let extra: i64 = in_month(AdjustmentKind::Adjustment).sum();
      let expected = base_rent + extra;
      let (paid, pending_paid) = sum_payments(
        payments.iter().copied().filter(|p| p.month.trim() == month),
        pending_ids,
      );
      let rooms: BTreeSet<&str> = active.iter().map(|s| s.room_code.trim()).collect();
      MonthLedger {
        base_rent,
        overridden: override_rent.is_some(),
        adjustments: extra,
        expected,
        paid,
        pending_paid,
        rooms: rooms.into_iter().map(str::to_owned).collect(),
        status: MonthStatus::new(expected, paid),
        month,
      }
    })
    .collect();

  let with_status = |status| -> Vec<String> {
    months
      .iter()
      .filter(|m| m.status == status)
      .map(|m| m.month.clone())
      .collect()
  };
  let skipped_months = with_status(MonthStatus::Unpaid);
  let partial_months = with_status(MonthStatus::Partial);
  let opening_balance = i64::from(renter.opening_balance);
  let total_charged: i64 = months.iter().map(|m| m.expected).sum();
  let (total_paid, pending_paid) = sum_payments(payments.iter().copied(), pending_ids);
  RenterLedger {
    renter_id: renter.id,
    opening_balance,
    total_charged,
    total_paid,
    pending_paid,
    balance: opening_balance + total_charged - total_paid,
    months,
    skipped_months,
    partial_months,
  }
}

// ---------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------

/// Ledgers of `renters`, in the same order.
async fn load_ledgers(
  db: &DatabaseConnection,
  renters: &[renters::Model],
  as_of_month: &str,
) -> Result<Vec<RenterLedger>, String> {
  if parse_month(as_of_month).is_none() {
    return Err("Choose a valid month".to_owned());
  }
  if renters.is_empty() {
    return Ok(Vec::new());
  }
  let renter_ids: Vec<i32> = renters.iter().map(|r| r.id).collect();
  let stays = tenancies::Entity::find()
    .filter(tenancies::Column::RenterId.is_in(renter_ids.clone()))
    .all(db)
    .await
    .map_err(db_error("load stays"))?;
  let changes = if stays.is_empty() {
    Vec::new()
  } else {
    tenancy_rent_changes::Entity::find()
      .filter(tenancy_rent_changes::Column::TenancyId.is_in(stays.iter().map(|s| s.id)))
      .all(db)
      .await
      .map_err(db_error("load rent changes"))?
  };
  let adjustments = renter_adjustments::Entity::find()
    .filter(renter_adjustments::Column::RenterId.is_in(renter_ids.clone()))
    .all(db)
    .await
    .map_err(db_error("load adjustments"))?;
  let payments = rent_data::Entity::find()
    .filter(rent_data::Column::RentType.eq(RentType::Rent))
    .filter(rent_data::Column::RenterId.is_in(renter_ids))
    .all(db)
    .await
    .map_err(db_error("load payments"))?;
  let pending_ids: HashSet<i32> = if payments.is_empty() {
    HashSet::new()
  } else {
    verification_requests::Entity::find()
      .filter(verification_requests::Column::Id.is_in(payments.iter().map(|p| p.id)))
      .all(db)
      .await
      .map_err(db_error("load verification requests"))?
      .into_iter()
      .map(|v| v.id)
      .collect()
  };
  Ok(
    renters
      .iter()
      .map(|renter| {
        compute_renter_ledger(
          renter,
          &stays,
          &changes,
          &adjustments,
          &payments,
          &pending_ids,
          as_of_month,
        )
      })
      .collect(),
  )
}

/// Ledger of one renter up to `as_of_month`; `None` if the renter does not exist.
pub async fn renter_ledger(
  db: &DatabaseConnection,
  renter_id: i32,
  as_of_month: &str,
) -> Result<Option<RenterLedger>, String> {
  let renter = renters::Entity::find_by_id(renter_id)
    .one(db)
    .await
    .map_err(db_error("load renter"))?;
  Ok(
    load_ledgers(db, renter.as_slice(), as_of_month)
      .await?
      .pop(),
  )
}

/// Ledgers of every renter up to `as_of_month`, by renter id.
pub async fn all_renter_ledgers(
  db: &DatabaseConnection,
  as_of_month: &str,
) -> Result<HashMap<i32, RenterLedger>, String> {
  let renters = renters::Entity::find()
    .all(db)
    .await
    .map_err(db_error("load renters"))?;
  let ledgers = load_ledgers(db, &renters, as_of_month).await?;
  Ok(ledgers.into_iter().map(|l| (l.renter_id, l)).collect())
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::utils::db::now;

  const RENTER: i32 = 1;
  const OTHER: i32 = 2;

  fn day(raw: &str) -> NaiveDate {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").unwrap()
  }

  fn stay(
    id: i32,
    room_code: &str,
    monthly_rent: i32,
    start: &str,
    end: Option<&str>,
  ) -> tenancies::Model {
    tenancies::Model {
      id,
      room_code: room_code.into(),
      renter_id: RENTER,
      start_date: None,
      end_date: None,
      monthly_rent,
      billing_start_month: start.into(),
      billing_end_month: end.map(Into::into),
      deposit: None,
      occupants: None,
      notes: None,
      created_by: "u".into(),
      created_at: now(),
      updated_by: None,
      updated_at: now(),
    }
  }

  fn change(id: i32, tenancy_id: i32, month: &str, rent: i32) -> tenancy_rent_changes::Model {
    tenancy_rent_changes::Model {
      id,
      tenancy_id,
      effective_month: month.into(),
      monthly_rent: rent,
      reason: None,
      created_by: "u".into(),
      created_at: now(),
    }
  }

  fn adjust(kind: AdjustmentKind, month: &str, amount: i32) -> renter_adjustments::Model {
    renter_adjustments::Model {
      id: 1,
      renter_id: RENTER,
      month: month.into(),
      kind,
      amount,
      reason: None,
      created_by: "u".into(),
      created_at: now(),
      updated_by: None,
      updated_at: now(),
    }
  }

  fn pay(id: i32, month: &str, amount: i32) -> rent_data::Model {
    rent_data::Model {
      id,
      amount,
      date: day("2026-01-05"),
      month: month.into(),
      user_id: "u".into(),
      rent_type: RentType::Rent,
      renter_id: Some(RENTER),
      notes: None,
      created_at: now(),
      updated_at: now(),
    }
  }

  /// Everything one ledger is derived from.
  #[derive(Default)]
  struct Books {
    opening: i32,
    stays: Vec<tenancies::Model>,
    changes: Vec<tenancy_rent_changes::Model>,
    adjustments: Vec<renter_adjustments::Model>,
    payments: Vec<rent_data::Model>,
    pending: HashSet<i32>,
  }

  impl Books {
    fn ledger(&self, as_of: &str) -> RenterLedger {
      let renter = renters::Model {
        id: RENTER,
        name: "Ram".into(),
        phone: None,
        dob: None,
        age: None,
        age_on: None,
        address: None,
        notes: None,
        opening_balance: self.opening,
        created_by: "u".into(),
        created_at: now(),
        updated_at: now(),
      };
      let ledger = compute_renter_ledger(
        &renter,
        &self.stays,
        &self.changes,
        &self.adjustments,
        &self.payments,
        &self.pending,
        as_of,
      );
      assert_consistent(&ledger);
      ledger
    }
  }

  /// What must hold for any ledger.
  fn assert_consistent(l: &RenterLedger) {
    assert_eq!(
      l.balance,
      l.opening_balance + l.total_charged - l.total_paid
    );
    assert_eq!(
      l.total_charged,
      l.months.iter().map(|m| m.expected).sum::<i64>()
    );
    assert!(l.months.is_sorted_by(|a, b| a.month < b.month));
    assert!(l.pending_paid <= l.total_paid);
    for m in &l.months {
      assert_eq!(m.expected, m.base_rent + m.adjustments);
      assert!(m.pending_paid <= m.paid);
    }
  }

  fn expected(l: &RenterLedger) -> Vec<(&str, i64)> {
    l.months
      .iter()
      .map(|m| (m.month.as_str(), m.expected))
      .collect()
  }

  fn statuses(l: &RenterLedger) -> Vec<MonthStatus> {
    l.months.iter().map(|m| m.status).collect()
  }

  #[test]
  fn steps_months() {
    assert_eq!(format_month(2026, 3), "2026-03");
    assert_eq!(month_of(day("2026-03-31")), "2026-03");
    assert_eq!(next_month("2026-03").as_deref(), Some("2026-04"));
    assert_eq!(next_month("2026-12").as_deref(), Some("2027-01"));
    assert_eq!(next_month(" 2026-09 ").as_deref(), Some("2026-10"));
    assert_eq!(prev_month("2026-03").as_deref(), Some("2026-02"));
    assert_eq!(prev_month("2026-01").as_deref(), Some("2025-12"));
    for bad in ["", "2026", "2026-13", "2026-00", "2026-1", "junk"] {
      assert_eq!(next_month(bad), None);
      assert_eq!(prev_month(bad), None);
    }
    // The ends of the range `parse_month` accepts.
    assert_eq!(next_month("2100-12"), None);
    assert_eq!(prev_month("2000-01"), None);
  }

  #[test]
  fn lists_months() {
    assert_eq!(
      months_between("2025-11", "2026-02"),
      ["2025-11", "2025-12", "2026-01", "2026-02"]
    );
    assert_eq!(months_between("2026-02", "2026-02"), ["2026-02"]);
    assert_eq!(months_between(" 2026-02", "2026-03 ").len(), 2);
    assert!(months_between("2026-03", "2026-02").is_empty());
    assert!(months_between("junk", "2026-02").is_empty());
    assert!(months_between("2026-02", "9999-12").is_empty());
    // The whole accepted range ends by itself.
    assert_eq!(months_between("2000-01", "2100-12").len(), 101 * 12);
  }

  #[test]
  fn suggests_billing_end() {
    let end = |date: &str, start: &str| default_billing_end_month(day(date), start);
    assert_eq!(end("2026-04-01", "2025-06"), "2026-03");
    assert_eq!(end("2026-04-02", "2025-06"), "2026-04");
    assert_eq!(end("2026-04-30", "2025-06"), "2026-04");
    assert_eq!(end("2026-01-01", "2025-06"), "2025-12");
    // Never before the first billed month.
    assert_eq!(end("2026-04-01", "2026-04"), "2026-04");
    assert_eq!(end("2026-04-15", "2026-06 "), "2026-06");
  }

  #[test]
  fn stay_activity_includes_both_ends() {
    let closed = stay(1, "03", 2000, "2026-02", Some("2026-04"));
    let active = |m: &str| stay_active_in_month(&closed, m);
    assert!(!active("2026-01"));
    assert!(active("2026-02"));
    assert!(active(" 2026-04 "));
    assert!(!active("2026-05"));
    let open = stay(1, "03", 2000, "2026-02", None);
    assert!(stay_active_in_month(&open, "2090-01"));
  }

  #[test]
  fn latest_rent_change_applies() {
    let s = stay(1, "03", 2000, "2026-01", None);
    let changes = [
      change(3, 1, "2026-06", 2600),
      change(1, 1, "2026-03", 2200),
      change(2, 1, "2026-03", 2300), // same month: the later row wins
      change(4, 9, "2026-01", 9999), // another stay
    ];
    let rent = |m: &str| effective_stay_rent(&s, &changes, m);
    assert_eq!(rent("2026-02"), 2000);
    assert_eq!(rent("2026-03"), 2300);
    assert_eq!(rent("2026-05"), 2300);
    assert_eq!(rent("2026-06"), 2600);
    assert_eq!(rent("2027-01"), 2600);
    assert_eq!(effective_stay_rent(&s, &[], "2026-06"), 2000);
  }

  #[test]
  fn status_text() {
    assert_eq!(MonthStatus::Partial.slug(), "partial");
    assert_eq!(MonthStatus::Waived.label(), "Waived");
  }

  #[test]
  fn single_room_paid_partial_and_skipped() {
    let books = Books {
      stays: vec![stay(1, "03", 2000, "2026-01", None)],
      payments: vec![
        pay(1, "2026-01", 2000),
        pay(2, "2026-02", 700),
        pay(3, "2026-02", 800),
        pay(4, "2026-04", 1200),
        pay(5, "2026-04", 800),
      ],
      ..Books::default()
    };
    let l = books.ledger("2026-04");
    assert_eq!(
      statuses(&l),
      [
        MonthStatus::Paid,
        MonthStatus::Partial,
        MonthStatus::Unpaid,
        MonthStatus::Paid
      ]
    );
    assert_eq!(l.months[1].paid, 1500);
    assert_eq!(l.months[0].rooms, ["03"]);
    assert_eq!(l.partial_months, ["2026-02"]);
    assert_eq!(l.skipped_months, ["2026-03"]);
    assert_eq!(
      (l.total_charged, l.total_paid, l.balance),
      (8000, 5500, 2500)
    );
  }

  #[test]
  fn opening_dues_are_paid_off() {
    let mut books = Books {
      opening: 5000,
      stays: vec![stay(1, "03", 2000, "2026-01", None)],
      payments: vec![pay(1, "2026-01", 2000)],
      ..Books::default()
    };
    assert_eq!(books.ledger("2026-01").balance, 5000);
    // Tagged to a month before billing started: no month row, still counted.
    books.payments.push(pay(2, "2025-12", 5000));
    let l = books.ledger("2026-01");
    assert_eq!(expected(&l), [("2026-01", 2000)]);
    assert_eq!((l.total_paid, l.balance), (7000, 0));
  }

  #[test]
  fn opening_credit_covers_rent() {
    let books = Books {
      opening: -3000,
      stays: vec![stay(1, "03", 2000, "2026-01", None)],
      ..Books::default()
    };
    assert_eq!(books.ledger("2025-12").balance, -3000);
    assert_eq!(books.ledger("2026-01").balance, -1000);
    assert_eq!(books.ledger("2026-02").balance, 1000);
  }

  #[test]
  fn former_renter_without_stays() {
    let mut books = Books {
      opening: 2000,
      ..Books::default()
    };
    assert_eq!(books.ledger("2026-05").balance, 2000);
    books.payments.push(pay(1, "2026-03", 500));
    assert_eq!(books.ledger("2026-05").balance, 1500);
    books.payments.push(pay(2, "2026-05", 1500));
    let l = books.ledger("2026-05");
    assert!(l.months.is_empty() && l.skipped_months.is_empty());
    assert_eq!((l.total_charged, l.balance), (0, 0));
  }

  #[test]
  fn clubbed_rooms_add_up() {
    for (first, second) in [(2000, 1500), (3500, 0)] {
      let mut books = Books {
        // Listed out of order: rooms come out sorted.
        stays: vec![
          stay(2, "04", second, "2026-01", None),
          stay(1, "03", first, "2026-01", None),
        ],
        payments: vec![pay(1, "2026-01", 3500)],
        ..Books::default()
      };
      let l = books.ledger("2026-01");
      assert_eq!(l.months[0].rooms, ["03", "04"]);
      assert_eq!(l.months[0].expected, 3500);
      assert_eq!(l.months[0].status, MonthStatus::Paid);
      assert_eq!(l.balance, 0);

      books.payments = vec![pay(1, "2026-01", 1000)];
      let l = books.ledger("2026-01");
      assert_eq!(l.partial_months, ["2026-01"]);
      assert_eq!(l.balance, 2500);
    }
  }

  #[test]
  fn same_room_twice_is_listed_once() {
    let books = Books {
      stays: vec![
        stay(1, "03", 1000, "2026-01", Some("2026-01")),
        stay(2, "03", 1200, "2026-01", None),
      ],
      ..Books::default()
    };
    assert_eq!(books.ledger("2026-01").months[0].rooms, ["03"]);
  }

  #[test]
  fn free_room_alone_is_waived() {
    let books = Books {
      stays: vec![stay(1, "04", 0, "2026-01", None)],
      ..Books::default()
    };
    let l = books.ledger("2026-02");
    assert_eq!(statuses(&l), [MonthStatus::Waived, MonthStatus::Waived]);
    assert!(l.skipped_months.is_empty());
    assert_eq!(l.balance, 0);
  }

  #[test]
  fn rent_hike_keeps_past_months() {
    let books = Books {
      stays: vec![
        stay(1, "03", 2000, "2026-01", None),
        stay(2, "04", 1000, "2026-01", None),
      ],
      changes: vec![change(2, 1, "2026-04", 2500), change(1, 1, "2026-02", 2200)],
      ..Books::default()
    };
    assert_eq!(
      expected(&books.ledger("2026-05")),
      [
        ("2026-01", 3000),
        ("2026-02", 3200),
        ("2026-03", 3200),
        ("2026-04", 3500),
        ("2026-05", 3500),
      ]
    );
  }

  #[test]
  fn override_replaces_the_rent() {
    let books = Books {
      stays: vec![
        stay(1, "03", 2000, "2026-01", None),
        stay(2, "04", 1500, "2026-01", None),
      ],
      adjustments: vec![
        adjust(AdjustmentKind::Override, "2026-02", 3000), // discount
        adjust(AdjustmentKind::Override, "2026-03", 0),    // waiver
        adjust(AdjustmentKind::Override, "2026-04", 4000), // special month
      ],
      payments: vec![pay(1, "2026-02", 3000)],
      ..Books::default()
    };
    let l = books.ledger("2026-04");
    assert_eq!(
      expected(&l),
      [
        ("2026-01", 3500),
        ("2026-02", 3000),
        ("2026-03", 0),
        ("2026-04", 4000),
      ]
    );
    assert_eq!(
      l.months.iter().map(|m| m.overridden).collect::<Vec<_>>(),
      [false, true, true, true]
    );
    assert_eq!(l.months[1].status, MonthStatus::Paid);
    assert_eq!(l.months[2].status, MonthStatus::Waived);
    assert_eq!(l.months[2].rooms, ["03", "04"]);
    assert_eq!(l.skipped_months, ["2026-01", "2026-04"]);
    assert_eq!(l.balance, 7500);
  }

  #[test]
  fn repair_fee_stacks_on_rent() {
    let mut books = Books {
      stays: vec![stay(1, "03", 2000, "2026-01", None)],
      adjustments: vec![adjust(AdjustmentKind::Adjustment, "2026-01", 400)],
      payments: vec![pay(1, "2026-01", 2000)],
      ..Books::default()
    };
    let l = books.ledger("2026-01");
    let m = &l.months[0];
    assert_eq!((m.base_rent, m.adjustments, m.expected), (2000, 400, 2400));
    assert!(!m.overridden);
    assert_eq!(m.status, MonthStatus::Partial);
    assert_eq!(l.balance, 400);

    // Several adjustments add up, on top of an override too.
    books.adjustments.extend([
      adjust(AdjustmentKind::Adjustment, "2026-01", -100),
      adjust(AdjustmentKind::Override, "2026-01", 1700),
    ]);
    let l = books.ledger("2026-01");
    assert_eq!(l.months[0].expected, 2000);
    assert_eq!(l.months[0].status, MonthStatus::Paid);
  }

  #[test]
  fn write_off_clears_the_balance() {
    // Left in January owing ₹2,000, written off in March.
    let mut books = Books {
      stays: vec![stay(1, "03", 2000, "2026-01", Some("2026-01"))],
      ..Books::default()
    };
    assert_eq!(books.ledger("2026-03").balance, 2000);
    books.adjustments = vec![adjust(AdjustmentKind::Adjustment, "2026-03", -2000)];
    let l = books.ledger("2026-03");
    assert_eq!(expected(&l), [("2026-01", 2000), ("2026-03", -2000)]);
    assert_eq!(l.months[1].status, MonthStatus::Waived);
    assert!(l.months[1].rooms.is_empty());
    assert_eq!((l.total_paid, l.balance), (0, 0));
    // Not in effect yet before March.
    assert_eq!(books.ledger("2026-02").balance, 2000);
  }

  #[test]
  fn transfer_carries_dues_over() {
    // Moved from 03 to 12 on 15 March: 03 is billed for March, 12 from April.
    let books = Books {
      stays: vec![
        stay(1, "03", 2000, "2026-02", Some("2026-03")),
        stay(2, "12", 3000, "2026-04", None),
      ],
      payments: vec![pay(1, "2026-02", 2000), pay(2, "2026-04", 3000)],
      ..Books::default()
    };
    let l = books.ledger("2026-04");
    assert_eq!(
      expected(&l),
      [("2026-02", 2000), ("2026-03", 2000), ("2026-04", 3000)]
    );
    assert_eq!(l.months[1].rooms, ["03"]);
    assert_eq!(l.months[2].rooms, ["12"]);
    assert_eq!(l.skipped_months, ["2026-03"]);
    assert_eq!(l.balance, 2000);
  }

  #[test]
  fn lump_sum_settles_several_months() {
    let books = Books {
      stays: vec![stay(1, "03", 2000, "2026-01", None)],
      payments: vec![pay(1, "2026-02", 4000)],
      ..Books::default()
    };
    let l = books.ledger("2026-02");
    assert_eq!(statuses(&l), [MonthStatus::Unpaid, MonthStatus::Paid]);
    assert_eq!(l.months[1].paid, 4000);
    assert_eq!(l.balance, 0);
  }

  #[test]
  fn advance_is_credit_until_due() {
    let books = Books {
      stays: vec![stay(1, "03", 2000, "2026-01", None)],
      payments: vec![pay(1, "2026-01", 2000), pay(2, "2026-02", 2000)],
      ..Books::default()
    };
    let l = books.ledger("2026-01");
    assert_eq!(l.months.len(), 1);
    assert_eq!((l.total_paid, l.balance), (4000, -2000));
    let l = books.ledger("2026-02");
    assert_eq!(l.months[1].status, MonthStatus::Paid);
    assert_eq!(l.balance, 0);
  }

  #[test]
  fn future_stay_is_not_charged_yet() {
    let books = Books {
      opening: 1000,
      stays: vec![stay(1, "03", 2000, "2027-02", None)],
      payments: vec![pay(1, "2026-12", 300)],
      ..Books::default()
    };
    let l = books.ledger("2026-12");
    assert!(l.months.is_empty());
    assert_eq!((l.total_charged, l.balance), (0, 700));
  }

  #[test]
  fn pending_payments_count_and_are_shown() {
    let books = Books {
      stays: vec![stay(1, "03", 2000, "2026-01", None)],
      payments: vec![
        pay(1, "2026-01", 1500),
        pay(2, "2026-01", 500),
        pay(3, "2026-02", 2000), // an advance, also pending
      ],
      pending: HashSet::from([2, 3, 99]),
      ..Books::default()
    };
    let l = books.ledger("2026-01");
    let m = &l.months[0];
    assert_eq!((m.paid, m.pending_paid), (2000, 500));
    assert_eq!(m.status, MonthStatus::Paid);
    assert_eq!(
      (l.total_paid, l.pending_paid, l.balance),
      (4000, 2500, -2000)
    );
  }

  #[test]
  fn ignores_electricity_and_other_renters() {
    let mut books = Books {
      stays: vec![
        stay(1, "03", 2000, "2026-01", None),
        tenancies::Model {
          renter_id: OTHER,
          ..stay(2, "04", 9000, "2025-01", None)
        },
      ],
      changes: vec![change(1, 2, "2026-01", 9500)],
      adjustments: vec![renter_adjustments::Model {
        renter_id: OTHER,
        ..adjust(AdjustmentKind::Override, "2026-01", 1)
      }],
      payments: vec![
        rent_data::Model {
          rent_type: RentType::Electricity,
          ..pay(1, "2026-01", 600)
        },
        rent_data::Model {
          renter_id: Some(OTHER),
          ..pay(2, "2026-01", 700)
        },
        rent_data::Model {
          renter_id: None,
          ..pay(3, "2026-01", 800)
        },
      ],
      pending: HashSet::from([1, 2, 3]),
      ..Books::default()
    };
    let l = books.ledger("2026-01");
    assert_eq!(expected(&l), [("2026-01", 2000)]);
    assert_eq!(l.months[0].rooms, ["03"]);
    assert_eq!((l.total_paid, l.pending_paid, l.balance), (0, 0, 2000));
    books.payments.push(pay(4, "2026-01", 2000));
    assert_eq!(books.ledger("2026-01").balance, 0);
  }

  #[test]
  fn padded_months_match() {
    let books = Books {
      stays: vec![stay(1, "03", 2000, "2026-01 ", Some("2026-03 "))],
      changes: vec![change(1, 1, "2026-02 ", 2500)],
      adjustments: vec![adjust(AdjustmentKind::Adjustment, "2026-03 ", 100)],
      payments: vec![pay(1, "2026-02 ", 2500)],
      ..Books::default()
    };
    let l = books.ledger(" 2026-04 ");
    assert_eq!(
      expected(&l),
      [("2026-01", 2000), ("2026-02", 2500), ("2026-03", 2600)]
    );
    assert_eq!(l.months[1].status, MonthStatus::Paid);
  }
}

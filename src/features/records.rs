//! Rent records: queries, aggregation for the overview and charts, input
//! validation and writes. No markup here; access checks happen in the callers
//! (shards and procedures, via [`crate::features::auth`]).

use std::collections::{BTreeMap, HashSet};

use chrono::{Datelike, FixedOffset, NaiveDate, Utc};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait,
  QueryFilter, QueryOrder, QuerySelect, Set, TransactionTrait,
  sea_query::{Expr, ExprTrait, Query},
};

use crate::entities::rent_data::{self, RentType};
use crate::entities::verification_requests;

pub const MONTH_NAMES: [&str; 12] = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
];

/// Largest amount accepted for one record (₹).
pub const AMOUNT_MAX: i32 = 10_000_000;

/// One record as the UI needs it.
#[derive(Clone, Debug)]
pub struct Record {
  pub id: i32,
  pub amount: i32,
  pub date: NaiveDate,
  /// `YYYY-MM`.
  pub month: String,
  pub rent_type: RentType,
  pub user_id: String,
  /// Added by a non-admin and not approved yet.
  pub pending: bool,
}

impl Record {
  /// Amount as it counts in totals (electricity is negative).
  pub fn signed(&self) -> i64 {
    i64::from(self.amount) * self.rent_type.sign()
  }
}

/// Today in India (the app's users), for form defaults.
pub fn today() -> NaiveDate {
  let ist = FixedOffset::east_opt(5 * 3600 + 30 * 60).expect("valid offset");
  Utc::now().with_timezone(&ist).date_naive()
}

/// The month a new payment is usually for: the one before `today`.
pub fn default_month(today: NaiveDate) -> String {
  let (year, month) = if today.month() == 1 {
    (today.year() - 1, 12)
  } else {
    (today.year(), today.month() - 1)
  };
  format!("{year:04}-{month:02}")
}

/// `2026-03` → `(2026, 3)`.
pub fn parse_month(raw: &str) -> Option<(i32, u32)> {
  let (y, m) = raw.trim().split_once('-')?;
  if y.len() != 4 || m.len() != 2 {
    return None;
  }
  let year: i32 = y.parse().ok()?;
  let month: u32 = m.parse().ok()?;
  ((2000..=2100).contains(&year) && (1..=12).contains(&month)).then_some((year, month))
}

/// `2026-03` → `March 2026` (the input unchanged if it is not a month).
pub fn month_label(raw: &str) -> String {
  match parse_month(raw) {
    Some((year, month)) => format!("{} {year}", MONTH_NAMES[month as usize - 1]),
    None => raw.to_owned(),
  }
}

/// `₹12,34,567` (Indian digit grouping). Negative values get a leading minus.
pub fn inr(value: i64) -> String {
  let digits = value.unsigned_abs().to_string();
  let grouped = if digits.len() <= 3 {
    digits
  } else {
    let (head, tail) = digits.split_at(digits.len() - 3);
    let mut parts = Vec::new();
    let mut rest = head;
    while rest.len() > 2 {
      let (a, b) = rest.split_at(rest.len() - 2);
      parts.push(b);
      rest = a;
    }
    parts.push(rest);
    parts.reverse();
    format!("{},{tail}", parts.join(","))
  };
  if value < 0 {
    format!("-₹{grouped}")
  } else {
    format!("₹{grouped}")
  }
}

/// `5` → `5th`.
pub fn ordinal(day: u32) -> String {
  let suffix = match (day % 10, day % 100) {
    (_, 11..=13) => "th",
    (1, _) => "st",
    (2, _) => "nd",
    (3, _) => "rd",
    _ => "th",
  };
  format!("{day}{suffix}")
}

// ---------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------

async fn with_pending(
  db: &DatabaseConnection,
  rows: Vec<rent_data::Model>,
) -> Result<Vec<Record>, DbErr> {
  let ids: Vec<i32> = rows.iter().map(|r| r.id).collect();
  let pending: HashSet<i32> = if ids.is_empty() {
    HashSet::new()
  } else {
    verification_requests::Entity::find()
      .filter(verification_requests::Column::Id.is_in(ids))
      .all(db)
      .await?
      .into_iter()
      .map(|v| v.id)
      .collect()
  };
  Ok(
    rows
      .into_iter()
      .map(|r| Record {
        pending: pending.contains(&r.id),
        id: r.id,
        amount: r.amount,
        date: r.date,
        month: r.month.trim().to_owned(),
        rent_type: r.rent_type,
        user_id: r.user_id,
      })
      .collect(),
  )
}

/// Approval filter for [`latest`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
  All,
  Approved,
  Pending,
}

impl Status {
  /// `approved` / `pending`; anything else is [`Status::All`].
  pub fn parse(raw: &str) -> Self {
    match raw {
      "approved" => Self::Approved,
      "pending" => Self::Pending,
      _ => Self::All,
    }
  }
}

/// Newest records first (by payment date, then id), at most `limit`, optionally of
/// one type and approval status, plus the total count for that filter.
pub async fn latest(
  db: &DatabaseConnection,
  limit: u64,
  kind: Option<RentType>,
  status: Status,
) -> Result<(Vec<Record>, u64), DbErr> {
  let filtered = || {
    let mut query = rent_data::Entity::find();
    if let Some(kind) = kind {
      query = query.filter(rent_data::Column::RentType.eq(kind));
    }
    let pending_ids = Query::select()
      .column(verification_requests::Column::Id)
      .from(verification_requests::Entity)
      .to_owned();
    match status {
      Status::All => query,
      Status::Pending => query.filter(rent_data::Column::Id.in_subquery(pending_ids)),
      Status::Approved => query.filter(rent_data::Column::Id.not_in_subquery(pending_ids)),
    }
  };
  let total = filtered()
    .select_only()
    .column_as(Expr::col(rent_data::Column::Id).count(), "count")
    .into_tuple::<i64>()
    .one(db)
    .await?
    .unwrap_or(0);
  let rows = filtered()
    .order_by_desc(rent_data::Column::Date)
    .order_by_desc(rent_data::Column::Id)
    .limit(limit)
    .all(db)
    .await?;
  Ok((
    with_pending(db, rows).await?,
    u64::try_from(total).unwrap_or(0),
  ))
}

/// Records of the `months` most recent months that have any, plus how many months exist.
pub async fn recent_months(
  db: &DatabaseConnection,
  months: usize,
) -> Result<(Vec<Record>, usize), DbErr> {
  let all_months: Vec<String> = rent_data::Entity::find()
    .select_only()
    .column(rent_data::Column::Month)
    .distinct()
    .order_by_desc(rent_data::Column::Month)
    .into_tuple::<String>()
    .all(db)
    .await?;
  let Some(oldest) = all_months.get(months.min(all_months.len()).saturating_sub(1)) else {
    return Ok((Vec::new(), 0));
  };
  let rows = rent_data::Entity::find()
    .filter(rent_data::Column::Month.gte(oldest.clone()))
    .order_by_desc(rent_data::Column::Month)
    .order_by_asc(rent_data::Column::Date)
    .order_by_asc(rent_data::Column::Id)
    .all(db)
    .await?;
  Ok((with_pending(db, rows).await?, all_months.len()))
}

/// Totals for one month (all months that have records), oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonthTotal {
  pub month: String,
  pub rent: i64,
  pub electricity: i64,
}

impl MonthTotal {
  pub fn net(&self) -> i64 {
    self.rent - self.electricity
  }
}

pub async fn monthly_totals(db: &DatabaseConnection) -> Result<Vec<MonthTotal>, DbErr> {
  let rows: Vec<(String, RentType, i64)> = rent_data::Entity::find()
    .select_only()
    .column(rent_data::Column::Month)
    .column(rent_data::Column::RentType)
    .column_as(
      Expr::col(rent_data::Column::Amount).sum().cast_as("bigint"),
      "total",
    )
    .group_by(rent_data::Column::Month)
    .group_by(rent_data::Column::RentType)
    .into_tuple()
    .all(db)
    .await?;
  let mut by_month: BTreeMap<String, MonthTotal> = BTreeMap::new();
  for (month, kind, total) in rows {
    let month = month.trim().to_owned();
    let entry = by_month.entry(month.clone()).or_insert_with(|| MonthTotal {
      month,
      ..MonthTotal::default()
    });
    match kind {
      RentType::Rent => entry.rent += total,
      RentType::Electricity => entry.electricity += total,
    }
  }
  Ok(by_month.into_values().collect())
}

/// Number of records waiting for approval.
pub async fn pending_count(db: &DatabaseConnection) -> Result<u64, DbErr> {
  let count = verification_requests::Entity::find()
    .select_only()
    .column_as(
      Expr::col(verification_requests::Column::Id).count(),
      "count",
    )
    .into_tuple::<i64>()
    .one(db)
    .await?
    .unwrap_or(0);
  Ok(u64::try_from(count).unwrap_or(0))
}

// ---------------------------------------------------------------------------
// Overview grouping (year → month → day)
// ---------------------------------------------------------------------------

/// Payments of one kind on one day.
pub struct DayGroup {
  pub date: NaiveDate,
  /// `(amount, pending approval)`, in record order.
  pub amounts: Vec<(i32, bool)>,
}

pub struct MonthGroup {
  /// `YYYY-MM`.
  pub key: String,
  pub name: &'static str,
  pub net: i64,
  pub rent_total: i64,
  pub electricity_total: i64,
  pub rent: Vec<DayGroup>,
  pub electricity: Vec<DayGroup>,
}

pub struct YearGroup {
  pub year: i32,
  pub net: i64,
  pub months: Vec<MonthGroup>,
}

fn push_day(days: &mut Vec<DayGroup>, date: NaiveDate, amount: (i32, bool)) {
  match days.last_mut() {
    Some(day) if day.date == date => day.amounts.push(amount),
    _ => days.push(DayGroup {
      date,
      amounts: vec![amount],
    }),
  }
}

/// Group records (newest month first; within a month by date ascending) into
/// years and months.
pub fn group_by_year(records: &[Record]) -> Vec<YearGroup> {
  let mut years: Vec<YearGroup> = Vec::new();
  for record in records {
    let Some((year, month)) = parse_month(&record.month) else {
      continue;
    };
    if years.last().is_none_or(|y| y.year != year) {
      years.push(YearGroup {
        year,
        net: 0,
        months: Vec::new(),
      });
    }
    let y = years.last_mut().expect("pushed above");
    if y.months.last().is_none_or(|m| m.key != record.month) {
      y.months.push(MonthGroup {
        key: record.month.clone(),
        name: MONTH_NAMES[month as usize - 1],
        net: 0,
        rent_total: 0,
        electricity_total: 0,
        rent: Vec::new(),
        electricity: Vec::new(),
      });
    }
    let m = y.months.last_mut().expect("pushed above");
    y.net += record.signed();
    m.net += record.signed();
    match record.rent_type {
      RentType::Rent => {
        m.rent_total += i64::from(record.amount);
        push_day(&mut m.rent, record.date, (record.amount, record.pending));
      }
      RentType::Electricity => {
        m.electricity_total += i64::from(record.amount);
        push_day(
          &mut m.electricity,
          record.date,
          (record.amount, record.pending),
        );
      }
    }
  }
  years
}

// ---------------------------------------------------------------------------
// Writes
// ---------------------------------------------------------------------------

/// Form values as typed (validated by [`RecordInput::validate`]).
pub struct RecordInput {
  pub rent_type: String,
  /// `YYYY-MM-DD`.
  pub date: String,
  /// `YYYY-MM`.
  pub month: String,
  pub amount: String,
}

pub struct ValidRecord {
  pub rent_type: RentType,
  pub date: NaiveDate,
  pub month: String,
  pub amount: i32,
}

impl RecordInput {
  pub fn validate(&self) -> Result<ValidRecord, String> {
    let rent_type = RentType::parse(self.rent_type.trim())
      .ok_or_else(|| "Choose rent or electricity".to_owned())?;
    let date = NaiveDate::parse_from_str(self.date.trim(), "%Y-%m-%d")
      .map_err(|_| "Enter a valid payment date".to_owned())?;
    if !(2000..=2100).contains(&date.year()) {
      return Err("Enter a valid payment date".to_owned());
    }
    let (year, month) =
      parse_month(&self.month).ok_or_else(|| "Choose the month this payment is for".to_owned())?;
    let amount: i32 = self
      .amount
      .trim()
      .parse()
      .map_err(|_| "Amount must be a whole number of rupees".to_owned())?;
    if !(1..=AMOUNT_MAX).contains(&amount) {
      return Err(format!(
        "Amount must be between ₹1 and {}",
        inr(AMOUNT_MAX.into())
      ));
    }
    Ok(ValidRecord {
      rent_type,
      date,
      month: format!("{year:04}-{month:02}"),
      amount,
    })
  }
}

fn now() -> chrono::DateTime<FixedOffset> {
  Utc::now().fixed_offset()
}

fn db_error(action: &str, e: DbErr) -> String {
  eprintln!("{action} failed: {e}");
  "Database error, try again.".to_owned()
}

/// Add a record for `user_id`. Records added by non-admins are rent only and wait
/// for approval. Returns a short description for the toast.
pub async fn create(
  db: &DatabaseConnection,
  user_id: &str,
  is_admin: bool,
  input: &RecordInput,
) -> Result<String, String> {
  let valid = input.validate()?;
  if !is_admin && valid.rent_type != RentType::Rent {
    return Err("Only admins can add electricity records".to_owned());
  }
  let txn = db.begin().await.map_err(|e| db_error("begin", e))?;
  let created = rent_data::ActiveModel {
    amount: Set(valid.amount),
    date: Set(valid.date),
    month: Set(valid.month.clone()),
    user_id: Set(user_id.to_owned()),
    rent_type: Set(valid.rent_type),
    created_at: Set(now()),
    updated_at: Set(now()),
    ..Default::default()
  }
  .insert(&txn)
  .await
  .map_err(|e| db_error("insert record", e))?;
  if !is_admin {
    verification_requests::ActiveModel {
      id: Set(created.id),
    }
    .insert(&txn)
    .await
    .map_err(|e| db_error("insert verification request", e))?;
  }
  txn.commit().await.map_err(|e| db_error("commit", e))?;
  Ok(format!(
    "{} for {}",
    inr(valid.amount.into()),
    month_label(&valid.month)
  ))
}

async fn find(db: &impl ConnectionTrait, id: i32) -> Result<rent_data::Model, String> {
  rent_data::Entity::find_by_id(id)
    .one(db)
    .await
    .map_err(|e| db_error("find record", e))?
    .ok_or_else(|| "This record no longer exists".to_owned())
}

/// Update every field of record `id`. Admins edit anything and the approval
/// status is kept. Adders edit rent records only; an approved record they change
/// goes back to awaiting approval. Returns a short description for the toast.
pub async fn update(
  db: &DatabaseConnection,
  id: i32,
  is_admin: bool,
  input: &RecordInput,
) -> Result<String, String> {
  let valid = input.validate()?;
  let txn = db.begin().await.map_err(|e| db_error("begin", e))?;
  let existing = find(&txn, id).await?;
  let summary = format!(
    "{} for {}",
    inr(valid.amount.into()),
    month_label(&valid.month)
  );
  if !is_admin {
    if existing.rent_type != RentType::Rent {
      return Err("Only admins can edit electricity records".to_owned());
    }
    if valid.rent_type != RentType::Rent {
      return Err("Only admins can add electricity records".to_owned());
    }
    let unchanged = existing.amount == valid.amount
      && existing.date == valid.date
      && existing.month.trim() == valid.month;
    if unchanged {
      return Ok(summary);
    }
  }
  let mut active: rent_data::ActiveModel = existing.into();
  active.amount = Set(valid.amount);
  active.date = Set(valid.date);
  active.month = Set(valid.month.clone());
  active.rent_type = Set(valid.rent_type);
  active.updated_at = Set(now());
  active
    .update(&txn)
    .await
    .map_err(|e| db_error("update record", e))?;
  let mut reopened = false;
  if !is_admin {
    let pending = verification_requests::Entity::find_by_id(id)
      .one(&txn)
      .await
      .map_err(|e| db_error("find verification request", e))?;
    if pending.is_none() {
      verification_requests::ActiveModel { id: Set(id) }
        .insert(&txn)
        .await
        .map_err(|e| db_error("insert verification request", e))?;
      reopened = true;
    }
  }
  txn.commit().await.map_err(|e| db_error("commit", e))?;
  Ok(if reopened {
    format!("{summary}. It now awaits approval again.")
  } else {
    summary
  })
}

/// Delete record `id` (its verification request goes with it).
pub async fn delete(db: &DatabaseConnection, id: i32) -> Result<String, String> {
  let existing = find(db, id).await?;
  rent_data::Entity::delete_by_id(id)
    .exec(db)
    .await
    .map_err(|e| db_error("delete record", e))?;
  Ok(format!(
    "{} for {}",
    inr(existing.amount.into()),
    month_label(existing.month.trim())
  ))
}

/// Approve record `id` (remove its verification request).
pub async fn approve(db: &DatabaseConnection, id: i32) -> Result<String, String> {
  let existing = find(db, id).await?;
  verification_requests::Entity::delete_by_id(id)
    .exec(db)
    .await
    .map_err(|e| db_error("approve record", e))?;
  Ok(format!(
    "{} for {}",
    inr(existing.amount.into()),
    month_label(existing.month.trim())
  ))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn formats_rupees_with_indian_grouping() {
    assert_eq!(inr(0), "₹0");
    assert_eq!(inr(999), "₹999");
    assert_eq!(inr(1000), "₹1,000");
    assert_eq!(inr(12500), "₹12,500");
    assert_eq!(inr(123456), "₹1,23,456");
    assert_eq!(inr(12345678), "₹1,23,45,678");
    assert_eq!(inr(-4200), "-₹4,200");
  }

  #[test]
  fn ordinals() {
    assert_eq!(ordinal(1), "1st");
    assert_eq!(ordinal(2), "2nd");
    assert_eq!(ordinal(3), "3rd");
    assert_eq!(ordinal(11), "11th");
    assert_eq!(ordinal(12), "12th");
    assert_eq!(ordinal(21), "21st");
    assert_eq!(ordinal(30), "30th");
  }

  #[test]
  fn months() {
    assert_eq!(parse_month("2026-03"), Some((2026, 3)));
    assert_eq!(parse_month("2026-13"), None);
    assert_eq!(parse_month("26-03"), None);
    assert_eq!(month_label("2025-12"), "December 2025");
    let jan = NaiveDate::from_ymd_opt(2026, 1, 9).unwrap();
    assert_eq!(default_month(jan), "2025-12");
    let jul = NaiveDate::from_ymd_opt(2026, 7, 2).unwrap();
    assert_eq!(default_month(jul), "2026-06");
  }

  #[test]
  fn validates_input() {
    let input = |t: &str, d: &str, m: &str, a: &str| RecordInput {
      rent_type: t.into(),
      date: d.into(),
      month: m.into(),
      amount: a.into(),
    };
    let ok = input("rent", "2026-03-05", "2026-02", "5000")
      .validate()
      .unwrap();
    assert_eq!(ok.amount, 5000);
    assert_eq!(ok.month, "2026-02");
    assert!(
      input("gas", "2026-03-05", "2026-02", "5000")
        .validate()
        .is_err()
    );
    assert!(
      input("rent", "2026-02-30", "2026-02", "5000")
        .validate()
        .is_err()
    );
    assert!(
      input("rent", "2026-03-05", "2026-2", "5000")
        .validate()
        .is_err()
    );
    assert!(
      input("rent", "2026-03-05", "2026-02", "0")
        .validate()
        .is_err()
    );
    assert!(
      input("rent", "2026-03-05", "2026-02", "12.5")
        .validate()
        .is_err()
    );
  }

  #[test]
  fn parses_status() {
    assert_eq!(Status::parse("approved"), Status::Approved);
    assert_eq!(Status::parse("pending"), Status::Pending);
    assert_eq!(Status::parse("all"), Status::All);
    assert_eq!(Status::parse("junk"), Status::All);
  }

  #[test]
  fn groups_overview() {
    let rec = |id, month: &str, date: &str, kind, amount| Record {
      id,
      amount,
      date: NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap(),
      month: month.into(),
      rent_type: kind,
      user_id: "u".into(),
      pending: false,
    };
    let records = vec![
      rec(3, "2026-02", "2026-03-01", RentType::Rent, 5000),
      rec(4, "2026-02", "2026-03-01", RentType::Rent, 1000),
      rec(5, "2026-02", "2026-03-04", RentType::Electricity, 800),
      rec(1, "2025-12", "2026-01-02", RentType::Rent, 5000),
    ];
    let years = group_by_year(&records);
    assert_eq!(years.len(), 2);
    assert_eq!(years[0].year, 2026);
    assert_eq!(years[0].net, 5200);
    let feb = &years[0].months[0];
    assert_eq!(feb.rent.len(), 1);
    assert_eq!(feb.rent[0].amounts, vec![(5000, false), (1000, false)]);
    assert_eq!(feb.electricity_total, 800);
    assert_eq!(years[1].months[0].name, "December");
  }
}

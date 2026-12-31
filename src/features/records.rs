//! Rent records: queries, aggregation for the overview and charts, input
//! validation and writes. No markup here; access checks happen in the callers
//! (shards and procedures, via [`crate::features::auth`]).

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Datelike, FixedOffset, NaiveDate, Utc};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait,
  QueryFilter, QueryOrder, QuerySelect, Set, TransactionTrait,
  sea_query::{Expr, ExprTrait, Query},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::entities::rent_data::{self, RentType};
use crate::entities::{renters, tenancies, verification_requests};
use crate::features::audit::{self, Actor, AuditEntry};
use crate::features::lang::{self, Msg};
use crate::utils::db::{by_id, db_error, now};
use crate::{msg, tr};
use topcoat::context::Cx;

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
/// Longest note on a record, in characters.
pub const NOTES_MAX: usize = 500;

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
  /// Added or edited by a non-admin and not approved yet.
  pub pending: bool,
  /// What the pending review is about (`None` once approved).
  pub review: Option<Review>,
  /// Changes whenever the record does (see [`stamp`]): approve and reject send
  /// it back so they act on the values the admin saw.
  pub stamp: String,
  /// Who paid; `None` for electricity and for payments not linked to a renter.
  pub renter_id: Option<i32>,
  pub notes: Option<String>,
}

/// A pending review of a record: a new payment, or an edit of an approved one.
#[derive(Clone, Debug)]
pub struct Review {
  /// An adder changed an approved payment (`previous` holds the approved values).
  pub edit: bool,
  /// Who added or edited it (`None` on requests from before this was tracked).
  pub requested_by: Option<String>,
  /// The approved values an edit replaced.
  pub previous: Option<Snapshot>,
  /// See [`rejectable`].
  pub rejectable: bool,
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

/// `5 Mar 2026`.
pub fn date_label(date: NaiveDate) -> String {
  date.format("%-d %b %Y").to_string()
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
  let mut reviews: HashMap<i32, Review> = if ids.is_empty() {
    HashMap::new()
  } else {
    verification_requests::Entity::find()
      .filter(verification_requests::Column::Id.is_in(ids))
      .all(db)
      .await?
      .into_iter()
      .map(|v| {
        let review = Review {
          rejectable: rejectable(&v),
          edit: v.kind == verification_requests::KIND_EDIT,
          requested_by: v.requested_by,
          previous: v.previous.and_then(|p| serde_json::from_value(p).ok()),
        };
        (v.id, review)
      })
      .collect()
  };
  Ok(
    rows
      .into_iter()
      .map(|r| Record {
        review: reviews.remove(&r.id),
        pending: false,
        stamp: stamp(&r),
        id: r.id,
        amount: r.amount,
        date: r.date,
        month: r.month.trim().to_owned(),
        rent_type: r.rent_type,
        user_id: r.user_id,
        renter_id: r.renter_id,
        notes: r.notes,
      })
      .map(|mut r| {
        r.pending = r.review.is_some();
        r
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
// Renters a payment can be linked to
// ---------------------------------------------------------------------------

/// A renter in the "Renter" select of the record form.
#[derive(Clone, Debug)]
pub struct RenterOption {
  pub id: i32,
  pub name: String,
  /// Codes of the rooms they live in or, for a past renter, lived in.
  pub rooms: Vec<String>,
  /// Has a stay that has not ended.
  pub is_current: bool,
}

impl RenterOption {
  /// `Ravi Kumar · Room 03, 04`, `Sita Devi (past)`, or just the name of a
  /// renter who never had a room.
  pub fn label(&self, cx: &Cx) -> String {
    if self.rooms.is_empty() {
      self.name.clone()
    } else if self.is_current {
      tr!(cx, record_renter_current, name: self.name.as_str(), rooms: self.rooms.join(", "))
    } else {
      tr!(cx, record_renter_past, name: self.name.as_str())
    }
  }
}

/// Combines `(id, name)` renters with their `(renter id, room code, still open)`
/// stays: current renters first, then by name.
fn group_renters(
  renters: Vec<(i32, String)>,
  stays: Vec<(i32, String, bool)>,
) -> Vec<RenterOption> {
  let mut by_renter: HashMap<i32, Vec<(String, bool)>> = HashMap::new();
  for (renter_id, room, open) in stays {
    by_renter.entry(renter_id).or_default().push((room, open));
  }
  let mut options: Vec<RenterOption> = renters
    .into_iter()
    .map(|(id, name)| {
      let stays = by_renter.remove(&id).unwrap_or_default();
      let is_current = stays.iter().any(|(_, open)| *open);
      let mut rooms: Vec<String> = stays
        .into_iter()
        .filter(|(_, open)| *open == is_current)
        .map(|(room, _)| room)
        .collect();
      rooms.sort_unstable();
      rooms.dedup();
      RenterOption {
        id,
        name,
        rooms,
        is_current,
      }
    })
    .collect();
  options.sort_by_cached_key(|r| (!r.is_current, r.name.to_lowercase(), r.id));
  options
}

/// Every renter: those with an ongoing stay first, then the others, by name.
pub async fn renter_options(db: &DatabaseConnection) -> Result<Vec<RenterOption>, DbErr> {
  let renters: Vec<(i32, String)> = renters::Entity::find()
    .select_only()
    .column(renters::Column::Id)
    .column(renters::Column::Name)
    .into_tuple()
    .all(db)
    .await?;
  let stays: Vec<(i32, String, Option<NaiveDate>)> = tenancies::Entity::find()
    .select_only()
    .column(tenancies::Column::RenterId)
    .column(tenancies::Column::RoomCode)
    .column(tenancies::Column::EndDate)
    .into_tuple()
    .all(db)
    .await?;
  let stays = stays
    .into_iter()
    .map(|(renter_id, room, end)| (renter_id, room, end.is_none()))
    .collect();
  Ok(group_renters(renters, stays))
}

/// Names of the renters `ids` (repeats are fine).
pub async fn renter_names(
  db: &DatabaseConnection,
  ids: impl IntoIterator<Item = i32>,
) -> Result<HashMap<i32, String>, DbErr> {
  let ids: HashSet<i32> = ids.into_iter().collect();
  if ids.is_empty() {
    return Ok(HashMap::new());
  }
  let rows: Vec<(i32, String)> = renters::Entity::find()
    .select_only()
    .column(renters::Column::Id)
    .column(renters::Column::Name)
    .filter(renters::Column::Id.is_in(ids))
    .into_tuple()
    .all(db)
    .await?;
  Ok(rows.into_iter().collect())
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
  /// Empty or `0`: not linked to a renter.
  pub renter_id: String,
  pub notes: String,
}

pub struct ValidRecord {
  pub rent_type: RentType,
  pub date: NaiveDate,
  pub month: String,
  pub amount: i32,
  /// Always `None` for electricity.
  pub renter_id: Option<i32>,
  pub notes: Option<String>,
}

impl RecordInput {
  pub fn validate(&self) -> Result<ValidRecord, Msg> {
    let rent_type = RentType::parse(self.rent_type.trim()).ok_or_else(|| msg!(record_err_type))?;
    let date =
      NaiveDate::parse_from_str(self.date.trim(), "%Y-%m-%d").map_err(|_| msg!(record_err_date))?;
    if !(2000..=2100).contains(&date.year()) {
      return Err(msg!(record_err_date));
    }
    let (year, month) = parse_month(&self.month).ok_or_else(|| msg!(record_err_month))?;
    let amount: i32 = self
      .amount
      .trim()
      .parse()
      .map_err(|_| msg!(record_err_amount_whole))?;
    if !(1..=AMOUNT_MAX).contains(&amount) {
      return Err(msg!(record_err_amount_range, max: inr(AMOUNT_MAX.into())));
    }
    let renter_id = match self.renter_id.trim() {
      "" | "0" => None,
      raw => Some(
        raw
          .parse::<i32>()
          .ok()
          .filter(|id| *id > 0)
          .ok_or_else(|| msg!(record_err_renter))?,
      ),
    };
    if rent_type == RentType::Electricity && renter_id.is_some() {
      return Err(msg!(record_err_electricity_renter));
    }
    // One line: a note is shown inline (and in the approval comparison).
    let notes = self.notes.split_whitespace().collect::<Vec<_>>().join(" ");
    if notes.chars().count() > NOTES_MAX {
      return Err(msg!(record_err_notes, max: NOTES_MAX));
    }
    Ok(ValidRecord {
      rent_type,
      date,
      month: format!("{year:04}-{month:02}"),
      amount,
      renter_id,
      notes: (!notes.is_empty()).then_some(notes),
    })
  }
}

/// A record's change token: its `updated_at`, in microseconds.
pub fn stamp(row: &rent_data::Model) -> String {
  row.updated_at.timestamp_micros().to_string()
}

/// Record `id`, locked until the transaction ends. Every write locks the record
/// before its verification request, so concurrent ones queue up (no deadlocks,
/// and none acts on values another is changing).
async fn locked(db: &impl ConnectionTrait, id: i32) -> Result<rent_data::Model, Msg> {
  rent_data::Entity::find_by_id(id)
    .lock_exclusive()
    .one(db)
    .await
    .map_err(db_error("find record"))?
    .ok_or_else(|| msg!(record_err_missing))
}

/// ` from Ravi Kumar`, or nothing.
fn from_renter(renter: Option<&str>) -> String {
  renter
    .map(|name| format!(" from {name}"))
    .unwrap_or_default()
}

/// What a write did, for the toast: `₹5,000 for March 2026 from Ravi Kumar`,
/// with `outcome` one of `plain`, `reopened`, `deleted`, `restored`
/// (`record_done`).
fn describe(outcome: &'static str, amount: i32, month: &str, renter: Option<&str>) -> Msg {
  let (year, month) = parse_month(month.trim()).unwrap_or((0, 1));
  msg!(
    record_done,
    outcome,
    amount: inr(amount.into()),
    month,
    year: year.to_string(),
    has_renter: if renter.is_some() { "yes" } else { "no" },
    renter: renter.unwrap_or_default().to_owned(),
  )
}

/// `Added ₹5,000 rent for March 2026 from Ravi Kumar`, for the audit log.
fn audit_summary(verb: &str, row: &rent_data::Model, renter: Option<&str>) -> String {
  format!(
    "{verb} {} {} for {}{}",
    inr(row.amount.into()),
    row.rent_type.slug(),
    month_label(row.month.trim()),
    from_renter(renter)
  )
}

/// The fields of a record that users enter: in the audit log, and the approved
/// values an adder's edit replaced (`verification_requests.previous`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
  pub amount: i32,
  /// `YYYY-MM-DD`.
  pub date: String,
  /// `YYYY-MM`.
  pub month: String,
  /// `rent` / `electricity`.
  pub rent_type: String,
  pub renter_id: Option<i32>,
  /// The renter's name when the snapshot was taken.
  pub renter_name: Option<String>,
  pub notes: Option<String>,
}

impl Snapshot {
  fn of(row: &rent_data::Model, renter: Option<&str>) -> Self {
    Self {
      amount: row.amount,
      date: row.date.to_string(),
      month: row.month.trim().to_owned(),
      rent_type: row.rent_type.slug().to_owned(),
      renter_id: row.renter_id,
      renter_name: renter.map(str::to_owned),
      notes: row.notes.clone(),
    }
  }

  fn json(&self) -> Value {
    serde_json::to_value(self).unwrap_or(Value::Null)
  }
}

fn snapshot(row: &rent_data::Model, renter: Option<&str>) -> Value {
  Snapshot::of(row, renter).json()
}

/// One field an edit changed, as the admin compares them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
  /// `type`, `amount`, `date`, `month`, `renter` or `notes`.
  pub key: &'static str,
  /// The field's name in the request's language.
  pub field: String,
  pub before: String,
  pub after: String,
}

/// The fields of `current` that differ from the approved `previous` values, in
/// display form. `renter_before` / `renter_now` are the renters' current names
/// (the snapshot's name is used when the earlier renter's is not given).
pub fn review_changes(
  cx: &Cx,
  previous: &Snapshot,
  current: &Record,
  renter_before: Option<&str>,
  renter_now: Option<&str>,
) -> Vec<Change> {
  let kind = |slug: &str| match slug {
    "electricity" | "rent" => tr!(cx, record_kind, kind: slug),
    other => other.to_owned(),
  };
  let day = |raw: &str| {
    NaiveDate::parse_from_str(raw, "%Y-%m-%d")
      .map(|date| lang::date_label(cx, date))
      .unwrap_or_else(|_| raw.to_owned())
  };
  let text = |value: Option<&str>| value.map_or_else(|| "—".to_owned(), str::to_owned);
  let unknown = tr!(cx, common_unknown);
  let renter_label = |id: Option<i32>, name: Option<&str>| match id {
    None => "—".to_owned(),
    Some(_) => name.unwrap_or(&unknown).to_owned(),
  };
  let mut changes = Vec::new();
  let mut push = |key: &'static str, before: String, after: String| {
    if before != after {
      changes.push(Change {
        key,
        field: tr!(cx, record_field, field: key),
        before,
        after,
      });
    }
  };
  push(
    "type",
    kind(&previous.rent_type),
    kind(current.rent_type.slug()),
  );
  push(
    "amount",
    inr(previous.amount.into()),
    inr(current.amount.into()),
  );
  push(
    "date",
    day(&previous.date),
    lang::date_label(cx, current.date),
  );
  push(
    "month",
    lang::month_label(cx, &previous.month),
    lang::month_label(cx, &current.month),
  );
  if previous.renter_id != current.renter_id {
    push(
      "renter",
      renter_label(
        previous.renter_id,
        renter_before.or(previous.renter_name.as_deref()),
      ),
      renter_label(current.renter_id, renter_now),
    );
  }
  push(
    "notes",
    text(previous.notes.as_deref()),
    text(current.notes.as_deref()),
  );
  changes
}

/// Name of the renter `id`, who must exist.
async fn renter_name(db: &impl ConnectionTrait, id: Option<i32>) -> Result<Option<String>, Msg> {
  match id {
    Some(id) => {
      let renter = by_id::<renters::Entity>(db, id, msg!(record_err_renter_missing)).await?;
      Ok(Some(renter.name))
    }
    None => Ok(None),
  }
}

/// Logs `action` on record `id` in the caller's transaction.
async fn log(
  db: &impl ConnectionTrait,
  actor: Actor<'_>,
  action: &str,
  id: i32,
  summary: &str,
  details: Value,
) -> Result<(), Msg> {
  audit::record(
    db,
    AuditEntry {
      actor,
      action,
      entity_type: "record",
      entity_id: id.to_string(),
      summary,
      details,
    },
  )
  .await
}

/// Add a record as `actor`. Records added by non-admins are rent only, need a
/// renter and wait for approval. Returns a short description for the toast.
pub async fn create(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  is_admin: bool,
  input: &RecordInput,
) -> Result<Msg, Msg> {
  let valid = input.validate()?;
  if !is_admin {
    if valid.rent_type != RentType::Rent {
      return Err(msg!(record_err_admin_add_electricity));
    }
    if valid.renter_id.is_none() {
      return Err(msg!(record_err_renter_required));
    }
  }
  let txn = db.begin().await.map_err(db_error("begin"))?;
  let renter = renter_name(&txn, valid.renter_id).await?;
  let renter = renter.as_deref();
  let created = rent_data::ActiveModel {
    amount: Set(valid.amount),
    date: Set(valid.date),
    month: Set(valid.month),
    user_id: Set(actor.user_id.to_owned()),
    rent_type: Set(valid.rent_type),
    renter_id: Set(valid.renter_id),
    notes: Set(valid.notes),
    created_at: Set(now()),
    updated_at: Set(now()),
    ..Default::default()
  }
  .insert(&txn)
  .await
  .map_err(db_error("insert record"))?;
  if !is_admin {
    verification_requests::ActiveModel {
      id: Set(created.id),
      kind: Set(verification_requests::KIND_NEW.to_owned()),
      requested_by: Set(Some(actor.user_id.to_owned())),
      previous: Set(None),
      requested_at: Set(now()),
    }
    .insert(&txn)
    .await
    .map_err(db_error("insert verification request"))?;
  }
  let mut details = snapshot(&created, renter);
  details["pending"] = json!(!is_admin);
  let logged = audit_summary("Added", &created, renter);
  log(&txn, actor, "record.create", created.id, &logged, details).await?;
  txn.commit().await.map_err(db_error("commit"))?;
  Ok(describe("plain", created.amount, &created.month, renter))
}

/// Update every field of record `id`. Admins edit anything and the approval
/// status is kept. Adders edit only rent records they added that are linked to a
/// renter; an approved record they change goes back to awaiting approval, with
/// its approved values kept for the admin to compare (or put back with
/// [`reject`]). Saving without a change does nothing. Returns a short
/// description for the toast.
pub async fn update(
  db: &DatabaseConnection,
  id: i32,
  actor: Actor<'_>,
  is_admin: bool,
  input: &RecordInput,
) -> Result<Msg, Msg> {
  let valid = input.validate()?;
  let txn = db.begin().await.map_err(db_error("begin"))?;
  let existing = locked(&txn, id).await?;
  if !is_admin {
    if existing.user_id != actor.user_id {
      return Err(msg!(record_err_not_own));
    }
    if existing.rent_type != RentType::Rent {
      return Err(msg!(record_err_admin_edit_electricity));
    }
    if existing.renter_id.is_none() {
      return Err(msg!(record_err_admin_edit_unlinked));
    }
    if valid.rent_type != RentType::Rent {
      return Err(msg!(record_err_admin_add_electricity));
    }
    if valid.renter_id.is_none() {
      return Err(msg!(record_err_renter_required));
    }
  }
  let renter = renter_name(&txn, valid.renter_id).await?;
  let renter = renter.as_deref();
  let summary = describe("plain", valid.amount, &valid.month, renter);
  let unchanged = existing.amount == valid.amount
    && existing.date == valid.date
    && existing.month.trim() == valid.month
    && existing.rent_type == valid.rent_type
    && existing.renter_id == valid.renter_id
    && existing.notes == valid.notes;
  if unchanged {
    return Ok(summary);
  }
  let before = {
    let renter = renter_name(&txn, existing.renter_id).await?;
    Snapshot::of(&existing, renter.as_deref())
  };
  let mut active: rent_data::ActiveModel = existing.into();
  active.amount = Set(valid.amount);
  active.date = Set(valid.date);
  active.month = Set(valid.month);
  active.rent_type = Set(valid.rent_type);
  active.renter_id = Set(valid.renter_id);
  active.notes = Set(valid.notes);
  active.updated_at = Set(now());
  let updated = active
    .update(&txn)
    .await
    .map_err(db_error("update record"))?;
  let mut reopened = false;
  if !is_admin {
    let pending = verification_requests::Entity::find_by_id(id)
      .one(&txn)
      .await
      .map_err(db_error("find verification request"))?;
    if pending.is_none() {
      verification_requests::ActiveModel {
        id: Set(id),
        kind: Set(verification_requests::KIND_EDIT.to_owned()),
        requested_by: Set(Some(actor.user_id.to_owned())),
        previous: Set(Some(before.json())),
        requested_at: Set(now()),
      }
      .insert(&txn)
      .await
      .map_err(db_error("insert verification request"))?;
      reopened = true;
    }
  }
  let details = json!({
    "before": before.json(),
    "after": snapshot(&updated, renter),
    "reopened_verification": reopened,
  });
  let logged = audit_summary("Edited", &updated, renter);
  log(&txn, actor, "record.update", id, &logged, details).await?;
  txn.commit().await.map_err(db_error("commit"))?;
  Ok(if reopened {
    describe("reopened", updated.amount, &updated.month, renter)
  } else {
    summary
  })
}

/// Delete record `id` (its verification request goes with it).
pub async fn delete(db: &DatabaseConnection, id: i32, actor: Actor<'_>) -> Result<Msg, Msg> {
  let txn = db.begin().await.map_err(db_error("begin"))?;
  let existing = locked(&txn, id).await?;
  let renter = renter_name(&txn, existing.renter_id).await?;
  let renter = renter.as_deref();
  let deleted = rent_data::Entity::delete_by_id(id)
    .exec(&txn)
    .await
    .map_err(db_error("delete record"))?;
  // Someone else deleted it since it was loaded.
  if deleted.rows_affected == 0 {
    return Err(msg!(record_err_missing));
  }
  let mut details = snapshot(&existing, renter);
  details["added_by"] = json!(existing.user_id);
  let logged = audit_summary("Deleted", &existing, renter);
  let details = json!({ "deleted": details });
  log(&txn, actor, "record.delete", id, &logged, details).await?;
  txn.commit().await.map_err(db_error("commit"))?;
  Ok(describe("plain", existing.amount, &existing.month, renter))
}

/// Approve record `id` (remove its verification request), as long as it is
/// unchanged since the admin saw it (`seen` = its [`stamp`] then). Nothing is
/// logged if it was approved already.
pub async fn approve(
  db: &DatabaseConnection,
  id: i32,
  seen: &str,
  actor: Actor<'_>,
) -> Result<Msg, Msg> {
  let txn = db.begin().await.map_err(db_error("begin"))?;
  let existing = locked(&txn, id).await?;
  if stamp(&existing) != seen {
    return Err(msg!(record_err_changed));
  }
  let renter = renter_name(&txn, existing.renter_id).await?;
  let renter = renter.as_deref();
  let request = verification_requests::Entity::find_by_id(id)
    .lock_exclusive()
    .one(&txn)
    .await
    .map_err(db_error("find verification request"))?;
  let approved = verification_requests::Entity::delete_by_id(id)
    .exec(&txn)
    .await
    .map_err(db_error("approve record"))?;
  if let (true, Some(request)) = (approved.rows_affected > 0, request) {
    let details = json!({
      "amount": existing.amount,
      "month": existing.month.trim(),
      "date": existing.date.to_string(),
      "renter_id": existing.renter_id,
      "renter_name": renter,
      "kind": request.kind,
      "requested_by": request.requested_by,
      "previous": request.previous,
    });
    let logged = audit_summary("Approved", &existing, renter);
    log(&txn, actor, "record.approve", id, &logged, details).await?;
  }
  txn.commit().await.map_err(db_error("commit"))?;
  Ok(describe("plain", existing.amount, &existing.month, renter))
}

/// Whether [`reject`] can handle this request: an edit with its approved values,
/// or a new payment known to be one (requests from before kinds were tracked
/// default to `new` without `requested_by`, though some were edits).
pub fn rejectable(request: &verification_requests::Model) -> bool {
  if request.kind == verification_requests::KIND_EDIT {
    request.previous.is_some()
  } else {
    request.requested_by.is_some()
  }
}

/// Turn down the pending review of record `id`. A new payment is deleted; an
/// edit is undone: the approved values it replaced are put back and the record
/// counts as approved again. Like [`approve`], only while the record is
/// unchanged since the admin saw it (`seen`). Requests from before kinds were
/// tracked (`requested_by` unset) may be edits, so they are never deleted here.
/// Returns a short description for the toast.
pub async fn reject(
  db: &DatabaseConnection,
  id: i32,
  seen: &str,
  actor: Actor<'_>,
) -> Result<Msg, Msg> {
  let txn = db.begin().await.map_err(db_error("begin"))?;
  let existing = locked(&txn, id).await?;
  if stamp(&existing) != seen {
    return Err(msg!(record_err_changed));
  }
  let request = verification_requests::Entity::find_by_id(id)
    .lock_exclusive()
    .one(&txn)
    .await
    .map_err(db_error("find verification request"))?
    .ok_or_else(|| msg!(record_err_not_pending))?;
  let edit = request.kind == verification_requests::KIND_EDIT;
  if !rejectable(&request) {
    return Err(msg!(record_err_untracked));
  }
  let renter = renter_name(&txn, existing.renter_id).await?;
  let current = Snapshot::of(&existing, renter.as_deref());
  if !edit {
    rent_data::Entity::delete_by_id(id)
      .exec(&txn)
      .await
      .map_err(db_error("delete record"))?;
    let details = json!({
      "kind": request.kind,
      "requested_by": request.requested_by,
      "deleted": current.json(),
    });
    let logged = audit_summary("Rejected new", &existing, renter.as_deref());
    log(&txn, actor, "record.reject", id, &logged, details).await?;
    txn.commit().await.map_err(db_error("commit"))?;
    return Ok(describe(
      "deleted",
      existing.amount,
      &existing.month,
      renter.as_deref(),
    ));
  }
  let corrupt = || msg!(record_err_corrupt);
  let previous: Snapshot = request
    .previous
    .clone()
    .and_then(|p| serde_json::from_value(p).ok())
    .ok_or_else(corrupt)?;
  let rent_type = RentType::parse(&previous.rent_type).ok_or_else(corrupt)?;
  let date = NaiveDate::parse_from_str(&previous.date, "%Y-%m-%d").map_err(|_| corrupt())?;
  parse_month(&previous.month).ok_or_else(corrupt)?;
  let renter_before = match previous.renter_id {
    Some(rid) => Some(
      renters::Entity::find_by_id(rid)
        .one(&txn)
        .await
        .map_err(db_error("find renter"))?
        .ok_or_else(|| msg!(record_err_previous_renter))?
        .name,
    ),
    None => None,
  };
  let mut active: rent_data::ActiveModel = existing.into();
  active.amount = Set(previous.amount);
  active.date = Set(date);
  active.month = Set(previous.month.clone());
  active.rent_type = Set(rent_type);
  active.renter_id = Set(previous.renter_id);
  active.notes = Set(previous.notes.clone());
  active.updated_at = Set(now());
  let restored = active
    .update(&txn)
    .await
    .map_err(db_error("restore record"))?;
  verification_requests::Entity::delete_by_id(id)
    .exec(&txn)
    .await
    .map_err(db_error("delete verification request"))?;
  let details = json!({
    "kind": request.kind,
    "requested_by": request.requested_by,
    "before": current.json(),
    "after": snapshot(&restored, renter_before.as_deref()),
  });
  let logged = audit_summary(
    "Rejected edit, restored",
    &restored,
    renter_before.as_deref(),
  );
  log(&txn, actor, "record.reject", id, &logged, details).await?;
  txn.commit().await.map_err(db_error("commit"))?;
  Ok(describe(
    "restored",
    restored.amount,
    &restored.month,
    renter_before.as_deref(),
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
      renter_id: String::new(),
      notes: String::new(),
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

  fn linked(rent_type: &str, renter_id: &str, notes: &str) -> Result<ValidRecord, Msg> {
    RecordInput {
      rent_type: rent_type.into(),
      date: "2026-03-05".into(),
      month: "2026-02".into(),
      amount: "5000".into(),
      renter_id: renter_id.into(),
      notes: notes.into(),
    }
    .validate()
  }

  #[test]
  fn validates_renter() {
    for (raw, id) in [
      ("", None),
      (" ", None),
      ("0", None),
      ("5", Some(5)),
      (" 12 ", Some(12)),
    ] {
      assert_eq!(linked("rent", raw, "").unwrap().renter_id, id, "{raw:?}");
    }
    for raw in ["-1", "abc", "1.5", "99999999999"] {
      assert_eq!(
        linked("rent", raw, "")
          .err()
          .map(|e| e.english())
          .as_deref(),
        Some("Pick a valid renter"),
        "{raw:?}"
      );
    }
  }

  #[test]
  fn electricity_has_no_renter() {
    assert_eq!(linked("electricity", "", "").unwrap().renter_id, None);
    assert_eq!(linked("electricity", "0", "").unwrap().renter_id, None);
    assert_eq!(
      linked("electricity", "5", "")
        .err()
        .map(|e| e.english())
        .as_deref(),
      Some("Electricity records cannot be linked to a renter")
    );
  }

  #[test]
  fn validates_notes() {
    assert_eq!(linked("rent", "", "  ").unwrap().notes, None);
    assert_eq!(
      linked("electricity", "", " UPI ").unwrap().notes.as_deref(),
      Some("UPI")
    );
    // Characters, not bytes.
    assert!(linked("rent", "", &"₹".repeat(NOTES_MAX)).is_ok());
    assert!(linked("rent", "", &"a".repeat(NOTES_MAX + 1)).is_err());
  }

  #[test]
  fn lists_current_renters_first() {
    let renters = [
      (1, "Mohan"),
      (2, "Sita Devi"),
      (3, "ravi Kumar"),
      (4, "Anil"),
      (5, "Anil"),
    ]
    .map(|(id, name)| (id, name.to_owned()));
    let stays = [
      (2, "11", false),
      (3, "04", true),
      (3, "03", true),
      (3, "12", false),
      (5, "05", true),
      (4, "06", true),
    ]
    .map(|(id, room, open)| (id, room.to_owned(), open));
    let options = group_renters(renters.into(), stays.into());
    let cx = &crate::features::lang::test_cx(crate::features::lang::Lang::En);
    let labels: Vec<_> = options
      .iter()
      .map(|r| (r.id, crate::features::lang::plain(r.label(cx))))
      .collect();
    let expected = [
      (4, "Anil · Room 06"),
      (5, "Anil · Room 05"),
      (3, "ravi Kumar · Room 03, 04"),
      (1, "Mohan"),
      (2, "Sita Devi (past)"),
    ];
    assert_eq!(labels, expected.map(|(id, label)| (id, label.to_owned())));
  }

  #[test]
  fn audit_texts() {
    let row = rent_data::Model {
      id: 1,
      amount: 5000,
      date: NaiveDate::from_ymd_opt(2026, 3, 5).unwrap(),
      month: "2026-02".into(),
      user_id: "u".into(),
      rent_type: RentType::Rent,
      renter_id: Some(5),
      notes: None,
      created_at: now(),
      updated_at: now(),
    };
    assert_eq!(
      describe("plain", row.amount, &row.month, None),
      "₹5,000 for February 2026"
    );
    assert_eq!(
      describe("reopened", row.amount, &row.month, Some("Ravi")),
      "₹5,000 for February 2026 from Ravi. It now awaits approval again."
    );
    assert_eq!(
      audit_summary("Added", &row, Some("Ravi")),
      "Added ₹5,000 rent for February 2026 from Ravi"
    );
    assert_eq!(
      snapshot(&row, Some("Ravi")),
      json!({
        "amount": 5000,
        "date": "2026-03-05",
        "month": "2026-02",
        "rent_type": "rent",
        "renter_id": 5,
        "renter_name": "Ravi",
        "notes": null,
      })
    );
  }

  fn record(amount: i32, month: &str, renter_id: Option<i32>, notes: Option<&str>) -> Record {
    Record {
      id: 1,
      amount,
      date: NaiveDate::from_ymd_opt(2027, 1, 5).unwrap(),
      month: month.into(),
      rent_type: RentType::Rent,
      user_id: "u".into(),
      pending: true,
      review: None,
      stamp: String::new(),
      renter_id,
      notes: notes.map(str::to_owned),
    }
  }

  fn approved() -> Snapshot {
    Snapshot {
      amount: 5000,
      date: "2027-01-05".into(),
      month: "2026-12".into(),
      rent_type: "rent".into(),
      renter_id: Some(7),
      renter_name: Some("Ravi".into()),
      notes: None,
    }
  }

  #[test]
  fn review_changes_lists_only_what_changed() {
    let cx = &crate::features::lang::test_cx(crate::features::lang::Lang::En);
    let same = record(5000, "2026-12", Some(7), None);
    assert!(review_changes(cx, &approved(), &same, Some("Ravi"), Some("Ravi")).is_empty());

    let edited = record(4500, "2026-11", Some(8), Some("partial"));
    let changes = review_changes(cx, &approved(), &edited, None, Some("Sita"));
    let fields: Vec<_> = changes.iter().map(|c| c.field.as_str()).collect();
    assert_eq!(fields, ["Amount", "For month", "Renter", "Notes"]);
    assert_eq!(
      changes[0],
      Change {
        key: "amount",
        field: "Amount".into(),
        before: "₹5,000".into(),
        after: "₹4,500".into(),
      }
    );
    assert_eq!(
      crate::features::lang::plain(&changes[1].before),
      "December 2026"
    );
    // The snapshot's name stands in when the earlier renter's isn't given.
    assert_eq!(
      (changes[2].before.as_str(), changes[2].after.as_str()),
      ("Ravi", "Sita")
    );
    assert_eq!(
      (changes[3].before.as_str(), changes[3].after.as_str()),
      ("—", "partial")
    );
  }

  #[test]
  fn only_tracked_requests_are_rejectable() {
    let request =
      |kind: &str, by: Option<&str>, previous: Option<Value>| verification_requests::Model {
        id: 1,
        kind: kind.into(),
        requested_by: by.map(str::to_owned),
        previous,
        requested_at: now(),
      };
    assert!(rejectable(&request("new", Some("u"), None)));
    assert!(rejectable(&request(
      "edit",
      Some("u"),
      Some(approved().json())
    )));
    // From before kinds were tracked: may be an edit, so never deleted.
    assert!(!rejectable(&request("new", None, None)));
    assert!(!rejectable(&request("edit", Some("u"), None)));
  }

  #[test]
  fn notes_are_kept_on_one_line() {
    let input = RecordInput {
      rent_type: "rent".into(),
      date: "2027-01-05".into(),
      month: "2026-12".into(),
      amount: "5000".into(),
      renter_id: "7".into(),
      notes: "  part\nAmount: ₹5,000 →\t ₹5,000 ".into(),
    };
    assert_eq!(
      input.validate().unwrap().notes.as_deref(),
      Some("part Amount: ₹5,000 → ₹5,000")
    );
  }

  #[test]
  fn snapshot_round_trips_and_keeps_the_audit_shape() {
    let value = approved().json();
    assert_eq!(value["amount"], 5000);
    assert_eq!(value["rent_type"], "rent");
    assert_eq!(value["renter_name"], "Ravi");
    let back: Snapshot = serde_json::from_value(value).unwrap();
    assert_eq!(back, approved());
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
      review: None,
      stamp: String::new(),
      renter_id: None,
      notes: None,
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

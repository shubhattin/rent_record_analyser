//! Rooms, renters, documents and stays: queries, validation and writes. No
//! markup; access checks happen in the callers (shards, procedures and the
//! upload routes). Every write records who did it in `room_activity` (a line
//! everyone sees) and in the admin-only audit log (structured details).
//!
//! Stays (`tenancies`) give the occupancy: a room is occupied when it has a
//! stay with no end date. `start_date = None` means "since before records".
//! What a stay is billed is separate from its dates: whole months from
//! `billing_start_month` to `billing_end_month`, see [`crate::features::billing`].

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, NaiveDate};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection,
  DatabaseTransaction, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
  TransactionTrait, sea_query::IntoCondition,
};
use serde_json::{Value, json};

use crate::entities::renter_adjustments::{self, AdjustmentKind};
use crate::entities::renter_documents::{self, DocumentType};
use crate::entities::{
  rent_data, renter_files, renter_phones, renters, room_activity, rooms, tenancies,
  tenancy_rent_changes,
};
use crate::features::audit::{self, Actor, AuditEntry};
use crate::features::billing::{self, RenterLedger, effective_stay_rent};
use crate::features::lang::{self, Msg};
use crate::features::records::{date_label, default_month, inr, month_label, parse_month, today};
use crate::utils::db::{by_id, db_error, now};
use crate::{msg, t, tr, tr_in};
use topcoat::context::Cx;
use topcoat::l10n::Translation;

/// Longest name, label, phone or note accepted.
const NAME_MAX: usize = 100;
const LABEL_MAX: usize = 60;
const ADDRESS_MAX: usize = 500;
const NOTES_MAX: usize = 1000;
const REASON_MAX: usize = 500;
/// Largest rent, deposit, opening balance or adjustment (₹).
pub const MONEY_MAX: i32 = 10_000_000;
pub const OCCUPANTS_MAX: i16 = 50;

fn no_renter() -> Msg {
  msg!(rooms_err_no_renter)
}

fn no_document() -> Msg {
  msg!(rooms_err_no_document)
}

fn no_phone() -> Msg {
  msg!(rooms_err_no_phone)
}

fn billing_order() -> Msg {
  msg!(rooms_err_billing_order)
}

/// `(month, year)` arguments for `month_year` in a message; `raw` is `YYYY-MM`.
fn month_args(raw: &str) -> (u32, String) {
  let (year, month) = parse_month(raw).unwrap_or((0, 1));
  (month, year.to_string())
}

/// [`period_label`] in the request's language, for pages.
pub fn period_text(cx: &Cx, start: Option<NaiveDate>, end: Option<NaiveDate>) -> String {
  let start = start.map_or_else(
    || tr!(cx, rooms_before_records),
    |d| lang::date_label(cx, d),
  );
  let end = end.map_or_else(|| tr!(cx, rooms_now), |d| lang::date_label(cx, d));
  format!("{start} – {end}")
}

/// `5 Mar 2026 – now`, `before records – 2 Jan 2026`, in English for the
/// activity log.
pub fn period_label(start: Option<NaiveDate>, end: Option<NaiveDate>) -> String {
  let start = start.map_or_else(|| "Before records".to_owned(), date_label);
  let end = end.map_or_else(|| "now".to_owned(), date_label);
  format!("{start} – {end}")
}

/// Whole years from `from` to `to`.
pub fn years_between(from: NaiveDate, to: NaiveDate) -> i32 {
  let mut years = to.year() - from.year();
  if (to.month(), to.day()) < (from.month(), from.day()) {
    years -= 1;
  }
  years
}

/// Current age: from the date of birth, else the age entered plus the years
/// since it was entered.
pub fn current_age(renter: &renters::Model, on: NaiveDate) -> Option<i32> {
  if let Some(dob) = renter.dob {
    return Some(years_between(dob, on).max(0));
  }
  let age = i32::from(renter.age?);
  let since = renter.age_on.map_or(0, |d| years_between(d, on).max(0));
  Some(age + since)
}

// ---------------------------------------------------------------------------
// Input parsing
// ---------------------------------------------------------------------------

/// Trimmed text, `None` when empty; errors past `max` characters.
fn optional_text(raw: &str, max: usize, what: &'static str) -> Result<Option<String>, Msg> {
  let text = raw.trim();
  if text.chars().count() > max {
    return Err(msg!(rooms_err_too_long, what, max));
  }
  Ok((!text.is_empty()).then(|| text.to_owned()))
}

/// `YYYY-MM-DD` or empty.
pub fn optional_date(raw: &str, what: &'static str) -> Result<Option<NaiveDate>, Msg> {
  let raw = raw.trim();
  if raw.is_empty() {
    return Ok(None);
  }
  let date =
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| msg!(rooms_err_invalid, what))?;
  if !(1900..=2100).contains(&date.year()) {
    return Err(msg!(rooms_err_invalid, what));
  }
  Ok(Some(date))
}

fn required_date(raw: &str, what: &'static str) -> Result<NaiveDate, Msg> {
  optional_date(raw, what)?.ok_or_else(|| msg!(rooms_err_required, what))
}

/// Whole rupees from `min` to [`MONEY_MAX`], `None` when empty. Takes a sign, then
/// `₹`, and commas: `-₹1,500`.
fn parse_money(raw: &str, what: &'static str, min: i32) -> Result<Option<i32>, Msg> {
  let raw = raw.trim();
  let (sign, rest) = match raw.strip_prefix(['+', '-']) {
    Some(rest) => (if raw.starts_with('-') { -1 } else { 1 }, rest),
    None => (1, raw),
  };
  let digits = rest.trim().trim_start_matches('₹').trim().replace(',', "");
  if digits.is_empty() && rest.len() == raw.len() {
    return Ok(None);
  }
  // `parse` alone would take a second sign.
  let value = digits
    .parse::<i64>()
    .ok()
    .filter(|_| digits.starts_with(|c: char| c.is_ascii_digit()))
    .ok_or_else(|| msg!(rooms_err_money_whole, what))?;
  i32::try_from(value * sign)
    .ok()
    .filter(|v| (min..=MONEY_MAX).contains(v))
    .map(Some)
    .ok_or_else(|| {
      msg!(
        rooms_err_money_range,
        what,
        min: inr(min.into()),
        max: inr(MONEY_MAX.into()),
      )
    })
}

/// Whole rupees or empty.
fn optional_money(raw: &str, what: &'static str) -> Result<Option<i32>, Msg> {
  parse_money(raw, what, 0)
}

/// Whole rupees; 0 is fine (a room clubbed with another, a rent-free stay).
fn required_money(raw: &str, what: &'static str) -> Result<i32, Msg> {
  parse_money(raw, what, 0)?.ok_or_else(|| msg!(rooms_err_required, what))
}

/// Whole rupees with an optional sign; empty is 0.
fn optional_signed_money(raw: &str, what: &'static str) -> Result<i32, Msg> {
  Ok(parse_money(raw, what, -MONEY_MAX)?.unwrap_or(0))
}

/// Whole rupees with an optional sign, not 0.
fn required_signed_nonzero_money(raw: &str, what: &'static str) -> Result<i32, Msg> {
  match parse_money(raw, what, -MONEY_MAX)? {
    None => Err(msg!(rooms_err_required, what)),
    Some(0) => Err(msg!(rooms_err_money_zero, what)),
    Some(value) => Ok(value),
  }
}

/// A month as `YYYY-MM`, or empty.
fn optional_month(raw: &str, what: &'static str) -> Result<Option<String>, Msg> {
  if raw.trim().is_empty() {
    return Ok(None);
  }
  let (year, month) = parse_month(raw).ok_or_else(|| msg!(rooms_err_invalid, what))?;
  Ok(Some(billing::format_month(year, month)))
}

/// A month as `YYYY-MM`.
fn required_month(raw: &str, what: &'static str) -> Result<String, Msg> {
  optional_month(raw, what)?.ok_or_else(|| msg!(rooms_err_required, what))
}

fn optional_occupants(raw: &str) -> Result<Option<i16>, Msg> {
  let raw = raw.trim();
  if raw.is_empty() {
    return Ok(None);
  }
  let value: i16 = raw.parse().map_err(|_| msg!(rooms_err_occupants_whole))?;
  if !(1..=OCCUPANTS_MAX).contains(&value) {
    return Err(msg!(rooms_err_occupants_range, max: OCCUPANTS_MAX));
  }
  Ok(Some(value))
}

/// Digits with optional `+`, spaces, dashes or brackets; 6 to 15 digits.
pub fn optional_phone(raw: &str) -> Result<Option<String>, Msg> {
  let raw = raw.trim();
  if raw.is_empty() {
    return Ok(None);
  }
  let allowed = raw
    .chars()
    .all(|c| c.is_ascii_digit() || matches!(c, '+' | ' ' | '-' | '(' | ')'));
  let digits = raw.chars().filter(char::is_ascii_digit).count();
  if !allowed || !(6..=15).contains(&digits) {
    return Err(msg!(rooms_err_phone));
  }
  Ok(Some(raw.split_whitespace().collect::<Vec<_>>().join(" ")))
}

fn required_name(raw: &str) -> Result<String, Msg> {
  optional_text(raw, NAME_MAX, "name")?.ok_or_else(|| msg!(rooms_err_name))
}

/// A room code: 2 or 3 digits.
pub fn valid_code(raw: &str) -> Option<String> {
  let code = raw.trim();
  ((2..=3).contains(&code.len()) && code.chars().all(|c| c.is_ascii_digit()))
    .then(|| code.to_owned())
}

// ---------------------------------------------------------------------------
// Activity and audit log
// ---------------------------------------------------------------------------

/// A change in progress: its transaction and who makes it. Dropping it without
/// [`Write::finish`] rolls back.
struct Write<'a> {
  txn: DatabaseTransaction,
  actor: Actor<'a>,
}

impl<'a> Write<'a> {
  async fn begin(db: &DatabaseConnection, actor: Actor<'a>) -> Result<Self, Msg> {
    let txn = db.begin().await.map_err(db_error("begin"))?;
    Ok(Self { txn, actor })
  }

  /// Record who did what, for the Activity view and per room / renter.
  async fn log(
    &self,
    action: &str,
    summary: &str,
    room_code: Option<&str>,
    renter_id: Option<i32>,
  ) -> Result<(), Msg> {
    room_activity::ActiveModel {
      user_id: Set(self.actor.user_id.to_owned()),
      action: Set(action.to_owned()),
      summary: Set(summary.to_owned()),
      room_code: Set(room_code.map(str::to_owned)),
      renter_id: Set(renter_id),
      created_at: Set(now()),
      ..Default::default()
    }
    .insert(&self.txn)
    .await
    .map_err(db_error("insert activity"))?;
    Ok(())
  }

  /// Add the audit log entry. `action` is `<entity type>.<verb>`.
  async fn audit(
    &self,
    action: &str,
    entity_id: impl ToString,
    summary: &str,
    details: Value,
  ) -> Result<(), Msg> {
    let entry = AuditEntry {
      actor: self.actor,
      action,
      entity_type: entity_type(action),
      entity_id: entity_id.to_string(),
      summary,
      details,
    };
    audit::record(&self.txn, entry).await
  }

  /// Log the change and commit. Returns the toast: [`done`] for `action`.
  async fn finish(
    self,
    action: &'static str,
    summary: String,
    room_code: Option<&str>,
    renter_id: Option<i32>,
  ) -> Result<Msg, Msg> {
    self.log(action, &summary, room_code, renter_id).await?;
    self.txn.commit().await.map_err(db_error("commit"))?;
    Ok(done(action, summary, room_code))
  }
}

/// The toast after a write: in English the activity `summary` itself, in Hindi
/// a sentence of its own for `action` (`rooms_done`), with the room code.
fn done(action: &'static str, summary: String, room: Option<&str>) -> Msg {
  msg!(
    rooms_done,
    action,
    summary,
    room: room.unwrap_or_default().to_owned(),
  )
}

/// `stay.transfer` → `stay`.
fn entity_type(action: &str) -> &str {
  action.split_once('.').map_or(action, |(kind, _)| kind)
}

/// An ID number for the audit log, which outlives the document: show at most a
/// third of the characters (capped at four, none for four or fewer).
fn mask_doc_number(number: Option<&str>) -> Option<String> {
  number.map(|number| {
    let len = number.chars().count();
    let visible = if len <= 4 { 0 } else { (len / 3).min(4) };
    let tail: String = number.chars().skip(len - visible).collect();
    format!("••••{tail}")
  })
}

/// Audit details of an update: the whole row before and after, and which fields
/// differ.
fn diff(before: Value, after: Value) -> Value {
  let changed: Vec<&String> = after
    .as_object()
    .into_iter()
    .flatten()
    .filter(|(key, value)| before.get(key) != Some(value))
    .map(|(key, _)| key)
    .collect();
  json!({ "changed": changed, "before": before, "after": after })
}

fn day(date: Option<NaiveDate>) -> Option<String> {
  date.map(|d| d.to_string())
}

fn room_json(r: &rooms::Model) -> Value {
  json!({
    "code": r.code,
    "rentable": r.rentable,
    "usage": r.usage,
    "notes": r.notes,
    "default_rent": r.default_rent,
  })
}

fn renter_json(r: &renters::Model) -> Value {
  json!({
    "id": r.id,
    "name": r.name,
    "phone": r.phone,
    "dob": day(r.dob),
    "age": r.age,
    "age_on": day(r.age_on),
    "address": r.address,
    "notes": r.notes,
    "opening_balance": r.opening_balance,
    "created_by": r.created_by,
    "created_at": r.created_at.to_rfc3339(),
  })
}

fn phone_json(p: &renter_phones::Model) -> Value {
  json!({
    "id": p.id,
    "renter_id": p.renter_id,
    "phone": p.phone,
    "label": p.label,
    "is_primary": p.is_primary,
    "created_by": p.created_by,
    "created_at": p.created_at.to_rfc3339(),
  })
}

/// [`renter_json`] with all of the renter's phone numbers.
fn renter_phones_json(renter: &renters::Model, phones: &[renter_phones::Model]) -> Value {
  let mut value = renter_json(renter);
  value["phones"] = json!(list_json(phones, phone_json));
  value
}

fn stay_json(s: &tenancies::Model) -> Value {
  json!({
    "id": s.id,
    "room_code": s.room_code,
    "renter_id": s.renter_id,
    "start_date": day(s.start_date),
    "end_date": day(s.end_date),
    "monthly_rent": s.monthly_rent,
    "billing_start_month": s.billing_start_month.trim(),
    "billing_end_month": s.billing_end_month.as_deref().map(str::trim),
    "deposit": s.deposit,
    "occupants": s.occupants,
    "notes": s.notes,
    "created_by": s.created_by,
    "created_at": s.created_at.to_rfc3339(),
  })
}

fn rent_change_json(c: &tenancy_rent_changes::Model) -> Value {
  json!({
    "id": c.id,
    "tenancy_id": c.tenancy_id,
    "effective_month": c.effective_month.trim(),
    "monthly_rent": c.monthly_rent,
    "reason": c.reason,
    "created_by": c.created_by,
    "created_at": c.created_at.to_rfc3339(),
  })
}

fn adjustment_json(a: &renter_adjustments::Model) -> Value {
  json!({
    "id": a.id,
    "renter_id": a.renter_id,
    "month": a.month.trim(),
    "kind": a.kind.slug(),
    "amount": a.amount,
    "reason": a.reason,
    "created_by": a.created_by,
    "created_at": a.created_at.to_rfc3339(),
  })
}

fn document_json(d: &renter_documents::Model) -> Value {
  json!({
    "id": d.id,
    "renter_id": d.renter_id,
    "doc_type": d.doc_type.slug(),
    "label": d.label,
    "number": mask_doc_number(d.number.as_deref()),
    "created_by": d.created_by,
    "created_at": d.created_at.to_rfc3339(),
  })
}

fn file_json(f: &renter_files::Model) -> Value {
  json!({
    "id": f.id,
    "renter_id": f.renter_id,
    "document_id": f.document_id,
    "object_key": f.object_key,
    "content_type": f.content_type,
    "size_bytes": f.size_bytes,
    "created_by": f.created_by,
    "created_at": f.created_at.to_rfc3339(),
  })
}

fn list_json<T>(rows: &[T], one: fn(&T) -> Value) -> Vec<Value> {
  rows.iter().map(one).collect()
}

/// Which entries to list.
#[derive(Clone, Copy, Debug)]
pub enum ActivityScope<'a> {
  All,
  Room(&'a str),
  Renter(i32),
}

/// Newest entries first.
pub async fn activity(
  db: &DatabaseConnection,
  scope: ActivityScope<'_>,
  limit: u64,
) -> Result<Vec<room_activity::Model>, Msg> {
  let mut query = room_activity::Entity::find();
  query = match scope {
    ActivityScope::All => query,
    ActivityScope::Room(code) => query.filter(room_activity::Column::RoomCode.eq(code)),
    ActivityScope::Renter(id) => query.filter(room_activity::Column::RenterId.eq(id)),
  };
  query
    .order_by_desc(room_activity::Column::CreatedAt)
    .order_by_desc(room_activity::Column::Id)
    .limit(limit)
    .all(db)
    .await
    .map_err(db_error("load activity"))
}

// ---------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------

/// A stay with the renter's name and its rent.
#[derive(Clone, Debug)]
pub struct Stay {
  pub stay: tenancies::Model,
  pub renter_name: String,
  /// Rent in effect in the month payments are due for now ([`default_month`]).
  pub current_rent: i32,
  /// Rent changes, earliest month first.
  pub rent_changes: Vec<tenancy_rent_changes::Model>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomState {
  Occupied,
  Vacant,
  NotRentable,
}

impl RoomState {
  pub fn slug(self) -> &'static str {
    match self {
      Self::Occupied => "occupied",
      Self::Vacant => "vacant",
      Self::NotRentable => "not_rentable",
    }
  }

  pub fn label(self) -> Translation<'static> {
    t!(room_state, state: self.slug())
  }
}

/// A room with its current stays.
#[derive(Clone, Debug)]
pub struct RoomInfo {
  pub room: rooms::Model,
  pub current: Vec<Stay>,
}

impl RoomInfo {
  /// Occupied wins over "not for rent": someone living there is shown.
  pub fn state(&self) -> RoomState {
    if !self.current.is_empty() {
      RoomState::Occupied
    } else if self.room.rentable {
      RoomState::Vacant
    } else {
      RoomState::NotRentable
    }
  }

  /// Sum of the current stays' rent; `None` when nobody lives there.
  pub fn rent(&self) -> Option<i64> {
    (!self.current.is_empty()).then(|| self.current.iter().map(|s| i64::from(s.current_rent)).sum())
  }
}

async fn renter_names(
  db: &impl ConnectionTrait,
  ids: impl IntoIterator<Item = i32>,
) -> Result<HashMap<i32, String>, Msg> {
  let mut ids: Vec<i32> = ids.into_iter().collect();
  ids.sort_unstable();
  ids.dedup();
  if ids.is_empty() {
    return Ok(HashMap::new());
  }
  Ok(
    renters::Entity::find()
      .filter(renters::Column::Id.is_in(ids))
      .all(db)
      .await
      .map_err(db_error("load renter names"))?
      .into_iter()
      .map(|r| (r.id, r.name))
      .collect(),
  )
}

/// Rent changes of the given stays, earliest month first.
async fn rent_changes_of(
  db: &impl ConnectionTrait,
  stays: &[tenancies::Model],
) -> Result<Vec<tenancy_rent_changes::Model>, Msg> {
  if stays.is_empty() {
    return Ok(Vec::new());
  }
  tenancy_rent_changes::Entity::find()
    .filter(tenancy_rent_changes::Column::TenancyId.is_in(stays.iter().map(|s| s.id)))
    .order_by_asc(tenancy_rent_changes::Column::EffectiveMonth)
    .order_by_asc(tenancy_rent_changes::Column::Id)
    .all(db)
    .await
    .map_err(db_error("load rent changes"))
}

/// Add each stay's renter name and rent.
async fn with_details(
  db: &impl ConnectionTrait,
  stays: Vec<tenancies::Model>,
) -> Result<Vec<Stay>, Msg> {
  let names = renter_names(db, stays.iter().map(|s| s.renter_id)).await?;
  let mut changes: HashMap<i32, Vec<tenancy_rent_changes::Model>> = HashMap::new();
  for change in rent_changes_of(db, &stays).await? {
    changes.entry(change.tenancy_id).or_default().push(change);
  }
  let month = default_month(today());
  Ok(
    stays
      .into_iter()
      .map(|stay| {
        let rent_changes = changes.remove(&stay.id).unwrap_or_default();
        Stay {
          renter_name: names
            .get(&stay.renter_id)
            .cloned()
            .unwrap_or_else(|| "Unknown".to_owned()),
          current_rent: effective_stay_rent(&stay, &rent_changes, &month),
          rent_changes,
          stay,
        }
      })
      .collect(),
  )
}

/// Open stays first, then the most recent start.
fn sort_stays(stays: &mut [tenancies::Model]) {
  stays.sort_by(|a, b| {
    a.end_date
      .is_some()
      .cmp(&b.end_date.is_some())
      .then_with(|| b.end_date.cmp(&a.end_date))
      .then_with(|| b.start_date.cmp(&a.start_date))
      .then_with(|| b.id.cmp(&a.id))
  });
}

/// Every room (by code) with its current stays.
pub async fn rooms_overview(db: &DatabaseConnection) -> Result<Vec<RoomInfo>, Msg> {
  let rooms = rooms::Entity::find()
    .order_by_asc(rooms::Column::Code)
    .all(db)
    .await
    .map_err(db_error("load rooms"))?;
  let open = tenancies::Entity::find()
    .filter(tenancies::Column::EndDate.is_null())
    .order_by_asc(tenancies::Column::StartDate)
    .order_by_asc(tenancies::Column::Id)
    .all(db)
    .await
    .map_err(db_error("load stays"))?;
  let mut by_room: BTreeMap<String, Vec<Stay>> = BTreeMap::new();
  for stay in with_details(db, open).await? {
    by_room
      .entry(stay.stay.room_code.clone())
      .or_default()
      .push(stay);
  }
  Ok(
    rooms
      .into_iter()
      .map(|room| RoomInfo {
        current: by_room.remove(&room.code).unwrap_or_default(),
        room,
      })
      .collect(),
  )
}

/// One room with its current stays, and all of its stays (open first).
pub async fn room_detail(
  db: &DatabaseConnection,
  code: &str,
) -> Result<Option<(RoomInfo, Vec<Stay>)>, Msg> {
  let Some(room) = rooms::Entity::find_by_id(code.to_owned())
    .one(db)
    .await
    .map_err(db_error("load room"))?
  else {
    return Ok(None);
  };
  let mut stays = tenancies::Entity::find()
    .filter(tenancies::Column::RoomCode.eq(code))
    .all(db)
    .await
    .map_err(db_error("load stays"))?;
  sort_stays(&mut stays);
  let stays = with_details(db, stays).await?;
  let current = stays
    .iter()
    .filter(|s| s.stay.end_date.is_none())
    .cloned()
    .collect();
  Ok(Some((RoomInfo { room, current }, stays)))
}

/// A renter in the list, with the rooms they are in now.
#[derive(Clone, Debug)]
pub struct RenterRow {
  pub renter: renters::Model,
  pub rooms: Vec<String>,
  /// The last day of their latest stay, when they have left every room.
  pub left_on: Option<NaiveDate>,
  pub has_stays: bool,
  /// The primary number first.
  pub phones: Vec<renter_phones::Model>,
  pub photo: Option<i32>,
  pub documents: usize,
}

/// Every renter, current ones first, then by name.
pub async fn renters_list(db: &DatabaseConnection) -> Result<Vec<RenterRow>, Msg> {
  let people = renters::Entity::find()
    .all(db)
    .await
    .map_err(db_error("load renters"))?;
  let stays = tenancies::Entity::find()
    .all(db)
    .await
    .map_err(db_error("load stays"))?;
  let photos = renter_files::Entity::find()
    .filter(renter_files::Column::DocumentId.is_null())
    .all(db)
    .await
    .map_err(db_error("load photos"))?;
  let documents = renter_documents::Entity::find()
    .all(db)
    .await
    .map_err(db_error("load documents"))?;
  let mut phones: HashMap<i32, Vec<renter_phones::Model>> = HashMap::new();
  for phone in phones_where(db, Condition::all()).await? {
    phones.entry(phone.renter_id).or_default().push(phone);
  }
  let mut rows: Vec<RenterRow> = people
    .into_iter()
    .map(|renter| {
      let mine: Vec<&tenancies::Model> =
        stays.iter().filter(|s| s.renter_id == renter.id).collect();
      let mut rooms: Vec<String> = mine
        .iter()
        .filter(|s| s.end_date.is_none())
        .map(|s| s.room_code.clone())
        .collect();
      rooms.sort();
      let left_on = if rooms.is_empty() {
        mine.iter().filter_map(|s| s.end_date).max()
      } else {
        None
      };
      RenterRow {
        photo: photos
          .iter()
          .filter(|p| p.renter_id == renter.id)
          .map(|p| p.id)
          .max(),
        documents: documents
          .iter()
          .filter(|d| d.renter_id == renter.id)
          .count(),
        has_stays: !mine.is_empty(),
        phones: phones.remove(&renter.id).unwrap_or_default(),
        rooms,
        left_on,
        renter,
      }
    })
    .collect();
  rows.sort_by(|a, b| {
    a.rooms
      .is_empty()
      .cmp(&b.rooms.is_empty())
      .then_with(|| {
        a.renter
          .name
          .to_lowercase()
          .cmp(&b.renter.name.to_lowercase())
      })
      .then_with(|| a.renter.id.cmp(&b.renter.id))
  });
  Ok(rows)
}

#[derive(Clone, Debug)]
pub struct DocumentInfo {
  pub doc: renter_documents::Model,
  pub files: Vec<renter_files::Model>,
}

#[derive(Clone, Debug)]
pub struct RenterDetail {
  pub renter: renters::Model,
  /// The primary number first.
  pub phones: Vec<renter_phones::Model>,
  pub photo: Option<renter_files::Model>,
  pub documents: Vec<DocumentInfo>,
  /// Open stays first.
  pub stays: Vec<tenancies::Model>,
  /// Rent changes of all of `stays`, earliest month first.
  pub rent_changes: Vec<tenancy_rent_changes::Model>,
  /// Overrides and adjustments, latest month first.
  pub adjustments: Vec<renter_adjustments::Model>,
  /// The account up to the month payments are due for now ([`default_month`]).
  pub ledger: RenterLedger,
  /// What keeps them from being deleted (`2 stays`, `1 payment`).
  pub delete_blockers: Vec<Msg>,
}

impl RenterDetail {
  pub fn can_delete(&self) -> bool {
    self.delete_blockers.is_empty()
  }
}

/// How many records (or non-zero opening balance) belong to a renter. Any of
/// them keeps the renter from being deleted.
struct LinkedRecords {
  stays: u64,
  payments: u64,
  adjustments: u64,
  documents: u64,
  /// The photo and the documents' files.
  files: u64,
  opening_balance: i32,
}

impl LinkedRecords {
  /// `2 stays`, `1 payment`, `₹5,000 opening balance`: only what there is.
  fn blockers(&self) -> Vec<Msg> {
    let mut parts: Vec<Msg> = [
      (self.stays, "stay"),
      (self.payments, "payment"),
      (self.adjustments, "adjustment"),
      (self.documents, "document"),
      (self.files, "file"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, what)| msg!(rooms_blocker, count, what))
    .collect();
    if self.opening_balance != 0 {
      parts.push(msg!(
        rooms_blocker_opening,
        amount: inr(self.opening_balance.into()),
      ));
    }
    parts
  }
}

async fn payment_count(db: &impl ConnectionTrait, renter_id: i32) -> Result<u64, Msg> {
  rent_data::Entity::find()
    .filter(rent_data::Column::RenterId.eq(renter_id))
    .count(db)
    .await
    .map_err(db_error("count payments"))
}

pub async fn renter_detail(db: &DatabaseConnection, id: i32) -> Result<Option<RenterDetail>, Msg> {
  let Some(renter) = renters::Entity::find_by_id(id)
    .one(db)
    .await
    .map_err(db_error("load renter"))?
  else {
    return Ok(None);
  };
  let phones = phones_of(db, id).await?;
  let files = renter_files::Entity::find()
    .filter(renter_files::Column::RenterId.eq(id))
    .order_by_asc(renter_files::Column::Id)
    .all(db)
    .await
    .map_err(db_error("load files"))?;
  let docs = renter_documents::Entity::find()
    .filter(renter_documents::Column::RenterId.eq(id))
    .order_by_asc(renter_documents::Column::Id)
    .all(db)
    .await
    .map_err(db_error("load documents"))?;
  let mut stays = tenancies::Entity::find()
    .filter(tenancies::Column::RenterId.eq(id))
    .all(db)
    .await
    .map_err(db_error("load stays"))?;
  sort_stays(&mut stays);
  let rent_changes = rent_changes_of(db, &stays).await?;
  let adjustments = adjustments_of(db, id).await?;
  let Some(ledger) = billing::renter_ledger(db, id, &default_month(today())).await? else {
    return Ok(None);
  };
  let delete_blockers = LinkedRecords {
    stays: stays.len() as u64,
    payments: payment_count(db, id).await?,
    adjustments: adjustments.len() as u64,
    documents: docs.len() as u64,
    files: files.len() as u64,
    opening_balance: renter.opening_balance,
  }
  .blockers();
  let photo = files
    .iter()
    .filter(|f| f.document_id.is_none())
    .max_by_key(|f| f.id)
    .cloned();
  let documents = docs
    .into_iter()
    .map(|doc| DocumentInfo {
      files: files
        .iter()
        .filter(|f| f.document_id == Some(doc.id))
        .cloned()
        .collect(),
      doc,
    })
    .collect();
  Ok(Some(RenterDetail {
    renter,
    phones,
    photo,
    documents,
    stays,
    rent_changes,
    adjustments,
    ledger,
    delete_blockers,
  }))
}

/// A renter's overrides and adjustments, latest month first.
async fn adjustments_of(
  db: &impl ConnectionTrait,
  renter_id: i32,
) -> Result<Vec<renter_adjustments::Model>, Msg> {
  renter_adjustments::Entity::find()
    .filter(renter_adjustments::Column::RenterId.eq(renter_id))
    .order_by_desc(renter_adjustments::Column::Month)
    .order_by_desc(renter_adjustments::Column::Id)
    .all(db)
    .await
    .map_err(db_error("load adjustments"))
}

pub async fn file(db: &DatabaseConnection, id: i32) -> Result<Option<renter_files::Model>, Msg> {
  renter_files::Entity::find_by_id(id)
    .one(db)
    .await
    .map_err(db_error("load file"))
}

// ---------------------------------------------------------------------------
// Rooms
// ---------------------------------------------------------------------------

pub struct RoomInput {
  pub rentable: bool,
  pub usage: String,
  pub notes: String,
  /// Rent suggested for new stays; may be empty.
  pub default_rent: String,
}

pub async fn update_room(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  code: &str,
  input: &RoomInput,
) -> Result<Msg, Msg> {
  let usage = optional_text(&input.usage, LABEL_MAX, "usage")?;
  let notes = optional_text(&input.notes, NOTES_MAX, "notes")?;
  let default_rent = optional_money(&input.default_rent, "default_rent")?;
  let w = Write::begin(db, actor).await?;
  let room = by_id::<rooms::Entity>(&w.txn, code.to_owned(), msg!(rooms_err_no_room)).await?;
  let mut changes = Vec::new();
  if room.rentable != input.rentable {
    changes.push(if input.rentable {
      "marked for rent".to_owned()
    } else {
      "marked not for rent".to_owned()
    });
  }
  if room.usage != usage {
    changes.push(match &usage {
      Some(u) => format!("use set to \u{201c}{u}\u{201d}"),
      None => "use cleared".to_owned(),
    });
  }
  if room.notes != notes {
    changes.push("notes changed".to_owned());
  }
  if room.default_rent != default_rent {
    changes.push(match default_rent {
      Some(rent) => format!("default rent set to {}", inr(rent.into())),
      None => "default rent cleared".to_owned(),
    });
  }
  if changes.is_empty() {
    return Ok(msg!(rooms_nothing_changed));
  }
  let before = room_json(&room);
  let mut active: rooms::ActiveModel = room.into();
  active.rentable = Set(input.rentable);
  active.usage = Set(usage);
  active.notes = Set(notes);
  active.default_rent = Set(default_rent);
  active.updated_by = Set(Some(actor.user_id.to_owned()));
  active.updated_at = Set(now());
  let room = active
    .update(&w.txn)
    .await
    .map_err(db_error("update room"))?;
  let summary = format!("Room {code}: {}", changes.join(", "));
  let details = diff(before, room_json(&room));
  w.audit("room.update", code, &summary, details).await?;
  w.finish("room_update", summary, Some(code), None).await
}

/// The room to move into: it must exist and be for rent.
/// With `hint`, the error adds that the room's settings can change it.
async fn rentable_room(db: &impl ConnectionTrait, code: &str, hint: bool) -> Result<(), Msg> {
  let missing = msg!(rooms_err_room_missing, code: code.to_owned());
  if !by_id::<rooms::Entity>(db, code, missing).await?.rentable {
    return Err(msg!(
      rooms_err_not_rentable,
      code: code.to_owned(),
      hint: if hint { "settings" } else { "none" },
    ));
  }
  Ok(())
}

// ---------------------------------------------------------------------------
// Stays
// ---------------------------------------------------------------------------

/// The terms of a stay, as typed; only the rent is required.
pub struct TermsInput {
  pub monthly_rent: String,
  pub deposit: String,
  pub occupants: String,
  pub notes: String,
}

struct Terms {
  monthly_rent: i32,
  deposit: Option<i32>,
  occupants: Option<i16>,
  notes: Option<String>,
}

impl TermsInput {
  fn validate(&self) -> Result<Terms, Msg> {
    Ok(Terms {
      monthly_rent: required_money(&self.monthly_rent, "monthly_rent")?,
      deposit: optional_money(&self.deposit, "deposit")?,
      occupants: optional_occupants(&self.occupants)?,
      notes: optional_text(&self.notes, NOTES_MAX, "notes")?,
    })
  }
}

/// Assign a renter (existing, or new when `renter_id` is 0) to a room.
pub struct AssignInput {
  pub room_code: String,
  pub renter_id: i32,
  pub new_name: String,
  pub new_phone: String,
  /// Whose or what the phone is; may be empty.
  pub new_phone_label: String,
  /// Optional permanent/home address for a new renter; may be empty.
  pub new_address: String,
  /// Dues (`+`) or credit (`-`) a new renter comes with; may be empty.
  pub new_opening_balance: String,
  /// Empty = since before records.
  pub start: String,
  /// First month charged, `YYYY-MM`.
  pub billing_start_month: String,
  pub terms: TermsInput,
}

pub async fn assign(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  input: &AssignInput,
) -> Result<Msg, Msg> {
  let code = valid_code(&input.room_code).ok_or_else(|| msg!(rooms_err_pick_room))?;
  let start = optional_date(&input.start, "start_date")?;
  let billing_start_month = required_month(&input.billing_start_month, "billing_start")?;
  let terms = input.terms.validate()?;
  let w = Write::begin(db, actor).await?;
  rentable_room(&w.txn, &code, true).await?;
  let (renter_id, name, created) = if input.renter_id > 0 {
    let renter = by_id::<renters::Entity>(&w.txn, input.renter_id, no_renter()).await?;
    (renter.id, renter.name, false)
  } else {
    let name = required_name(&input.new_name)?;
    let (phone, phone_label) = labelled_phone(&input.new_phone, &input.new_phone_label)?;
    let address = optional_text(&input.new_address, ADDRESS_MAX, "address")?;
    let opening_balance = optional_signed_money(&input.new_opening_balance, "opening_balance")?;
    let renter = renters::ActiveModel {
      name: Set(name.clone()),
      phone: Set(phone.clone()),
      address: Set(address),
      opening_balance: Set(opening_balance),
      created_by: Set(actor.user_id.to_owned()),
      created_at: Set(now()),
      updated_at: Set(now()),
      ..Default::default()
    }
    .insert(&w.txn)
    .await
    .map_err(db_error("insert renter"))?;
    let phones = first_phone(&w, renter.id, phone, phone_label).await?;
    let summary = format!("Added renter {name}");
    w.log("renter_create", &summary, None, Some(renter.id))
      .await?;
    let details = json!({ "renter": renter_phones_json(&renter, &phones) });
    w.audit("renter.create", renter.id, &summary, details)
      .await?;
    (renter.id, name, true)
  };
  if lives_in(&w.txn, &code, renter_id, 0).await? {
    return Err(msg!(rooms_err_already_lives, name: name.clone(), code: code.clone()));
  }
  let stay = tenancies::ActiveModel {
    room_code: Set(code.clone()),
    renter_id: Set(renter_id),
    start_date: Set(start),
    end_date: Set(None),
    monthly_rent: Set(terms.monthly_rent),
    billing_start_month: Set(billing_start_month),
    billing_end_month: Set(None),
    deposit: Set(terms.deposit),
    occupants: Set(terms.occupants),
    notes: Set(terms.notes),
    created_by: Set(actor.user_id.to_owned()),
    created_at: Set(now()),
    updated_by: Set(None),
    updated_at: Set(now()),
    ..Default::default()
  }
  .insert(&w.txn)
  .await
  .map_err(db_error("insert stay"))?;
  let since = start.map_or_else(|| "before records".to_owned(), date_label);
  let summary = format!("{name} moved into room {code} (from {since})");
  let details = json!({ "renter_name": name, "new_renter": created, "stay": stay_json(&stay) });
  w.audit("stay.assign", stay.id, &summary, details).await?;
  let (action, english) = if created {
    ("assign_new", format!("{summary}. New renter added."))
  } else {
    ("assign", summary.clone())
  };
  w.finish("assign", summary, Some(&code), Some(renter_id))
    .await?;
  Ok(done(action, english, Some(&code)))
}

async fn find_stay(db: &impl ConnectionTrait, id: i32) -> Result<tenancies::Model, Msg> {
  by_id::<tenancies::Entity>(db, id, msg!(rooms_err_no_stay)).await
}

/// Whether the renter has an ongoing stay in the room, other than stay `except`.
async fn lives_in(
  db: &impl ConnectionTrait,
  code: &str,
  renter_id: i32,
  except: i32,
) -> Result<bool, Msg> {
  let open = tenancies::Entity::find()
    .filter(tenancies::Column::RoomCode.eq(code))
    .filter(tenancies::Column::RenterId.eq(renter_id))
    .filter(tenancies::Column::EndDate.is_null())
    .filter(tenancies::Column::Id.ne(except))
    .one(db)
    .await
    .map_err(db_error("check stays"))?;
  Ok(open.is_some())
}

async fn renter_name(db: &impl ConnectionTrait, id: i32) -> Result<String, Msg> {
  Ok(
    renters::Entity::find_by_id(id)
      .one(db)
      .await
      .map_err(db_error("load renter"))?
      .map_or_else(|| "Unknown".to_owned(), |r| r.name),
  )
}

/// Every field of a stay, as typed.
pub struct StayInput {
  pub start: String,
  pub end: String,
  /// First month charged, `YYYY-MM`.
  pub billing_start_month: String,
  /// Last month charged. Empty = still charged, or worked out from `end`.
  pub billing_end_month: String,
  pub terms: TermsInput,
}

pub async fn update_stay(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  id: i32,
  input: &StayInput,
) -> Result<Msg, Msg> {
  let start = optional_date(&input.start, "start_date")?;
  let end = optional_date(&input.end, "end_date")?;
  if let (Some(s), Some(e)) = (start, end)
    && e < s
  {
    return Err(msg!(rooms_err_end_before_start));
  }
  let billing_start = required_month(&input.billing_start_month, "billing_start")?;
  // A stay that ended is never billed forever; reopening one (both ends empty)
  // clears its last billed month.
  let billing_end = optional_month(&input.billing_end_month, "billing_end")?
    .or_else(|| end.map(|end| billing::default_billing_end_month(end, &billing_start)));
  if billing_end.as_ref().is_some_and(|end| *end < billing_start) {
    return Err(billing_order());
  }
  let terms = input.terms.validate()?;
  let w = Write::begin(db, actor).await?;
  let stay = find_stay(&w.txn, id).await?;
  if end.is_none()
    && stay.end_date.is_some()
    && lives_in(&w.txn, &stay.room_code, stay.renter_id, id).await?
  {
    return Err(msg!(rooms_err_ongoing));
  }
  let name = renter_name(&w.txn, stay.renter_id).await?;
  let (code, renter_id) = (stay.room_code.clone(), stay.renter_id);
  let before = stay_json(&stay);
  let mut active: tenancies::ActiveModel = stay.into();
  active.start_date = Set(start);
  active.end_date = Set(end);
  active.billing_start_month = Set(billing_start);
  active.billing_end_month = Set(billing_end);
  active.monthly_rent = Set(terms.monthly_rent);
  active.deposit = Set(terms.deposit);
  active.occupants = Set(terms.occupants);
  active.notes = Set(terms.notes);
  active.updated_by = Set(Some(actor.user_id.to_owned()));
  active.updated_at = Set(now());
  let stay = active
    .update(&w.txn)
    .await
    .map_err(db_error("update stay"))?;
  let summary = format!(
    "Edited {name}'s stay in room {code} ({})",
    period_label(start, end)
  );
  let mut details = diff(before, stay_json(&stay));
  details["renter_name"] = json!(name);
  w.audit("stay.update", id, &summary, details).await?;
  w.finish("stay_update", summary, Some(&code), Some(renter_id))
    .await
}

/// End an ongoing stay on `end` (the move-out day). `billing_end` is the last
/// month charged; empty = worked out from `end`.
pub async fn end_stay(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  id: i32,
  end: &str,
  billing_end: &str,
) -> Result<Msg, Msg> {
  let end = required_date(end, "move_out")?;
  let billing_end = optional_month(billing_end, "last_billed")?;
  let w = Write::begin(db, actor).await?;
  let stay = find_stay(&w.txn, id).await?;
  if stay.end_date.is_some() {
    return Err(msg!(rooms_err_ended));
  }
  if stay.start_date.is_some_and(|s| end < s) {
    return Err(msg!(rooms_err_move_out_before));
  }
  let billing_end = billing_end
    .unwrap_or_else(|| billing::default_billing_end_month(end, &stay.billing_start_month));
  if billing_end.as_str() < stay.billing_start_month.trim() {
    return Err(billing_order());
  }
  let name = renter_name(&w.txn, stay.renter_id).await?;
  let (code, renter_id) = (stay.room_code.clone(), stay.renter_id);
  let before = stay_json(&stay);
  let mut active: tenancies::ActiveModel = stay.into();
  active.end_date = Set(Some(end));
  active.billing_end_month = Set(Some(billing_end.clone()));
  active.updated_by = Set(Some(actor.user_id.to_owned()));
  active.updated_at = Set(now());
  let stay = active.update(&w.txn).await.map_err(db_error("end stay"))?;
  let summary = format!(
    "{name} moved out of room {code} on {} (billed until {})",
    date_label(end),
    month_label(&billing_end)
  );
  let mut details = diff(before, stay_json(&stay));
  details["renter_name"] = json!(name);
  w.audit("stay.end", id, &summary, details).await?;
  w.finish("stay_end", summary, Some(&code), Some(renter_id))
    .await
}

/// When a renter changes rooms on `date`: the last month billed for the old room
/// (billed from `old_start`) and the first one for the new. Months left empty
/// follow from the others so that no month is billed for both rooms; that only
/// happens when both are typed in.
fn transfer_months(
  date: NaiveDate,
  old_start: &str,
  old_end: &str,
  new_start: &str,
) -> Result<(String, String), Msg> {
  let old_start = old_start.trim();
  let move_month = required_month(&billing::month_of(date), "moving_date")?;
  let old_end = optional_month(old_end, "old_room_end")?;
  let new_start = optional_month(new_start, "new_room_start")?;
  if old_end.as_deref().is_some_and(|end| end < old_start) {
    return Err(billing_order());
  }
  let old_end = match (old_end, &new_start) {
    (Some(end), _) => end,
    // The old room is billed for at least one month, so the new one can't start
    // in that month by accident.
    (None, Some(start)) => billing::prev_month(start)
      .filter(|end| end.as_str() >= old_start)
      .ok_or_else(|| {
        let (month, year) = month_args(old_start);
        msg!(rooms_err_old_billed, month, year)
      })?,
    (None, None) => billing::prev_month(&move_month)
      .unwrap_or_else(|| move_month.clone())
      .max(old_start.to_owned()),
  };
  let new_start = match new_start {
    Some(start) => start,
    None => billing::next_month(&old_end)
      .unwrap_or_else(|| old_end.clone())
      .max(move_month),
  };
  Ok((old_end, new_start))
}

/// Move a renter to another room on `date`: the stay ends that day and a new
/// one starts with the same deposit and people. For the months see
/// [`transfer_months`]; an empty `new_rent` keeps the rent.
#[allow(clippy::too_many_arguments)]
pub async fn transfer(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  id: i32,
  to_code: &str,
  date: &str,
  old_billing_end: &str,
  new_billing_start: &str,
  new_rent: &str,
) -> Result<Msg, Msg> {
  let to_code = valid_code(to_code).ok_or_else(|| msg!(rooms_err_pick_target))?;
  let date = required_date(date, "moving_date")?;
  let new_rent = optional_money(new_rent, "monthly_rent")?;
  let w = Write::begin(db, actor).await?;
  let stay = find_stay(&w.txn, id).await?;
  if stay.end_date.is_some() {
    return Err(msg!(rooms_err_ended));
  }
  if stay.room_code == to_code {
    return Err(msg!(rooms_err_same_room));
  }
  if stay.start_date.is_some_and(|s| date < s) {
    return Err(msg!(rooms_err_moving_before));
  }
  let (old_end, new_start) = transfer_months(
    date,
    &stay.billing_start_month,
    old_billing_end,
    new_billing_start,
  )?;
  rentable_room(&w.txn, &to_code, false).await?;
  let name = renter_name(&w.txn, stay.renter_id).await?;
  if lives_in(&w.txn, &to_code, stay.renter_id, 0).await? {
    return Err(msg!(rooms_err_already_lives, name: name.clone(), code: to_code.clone()));
  }
  let next_rent = match new_rent {
    Some(rent) => rent,
    None => {
      let changes = rent_changes_of(&w.txn, std::slice::from_ref(&stay)).await?;
      effective_stay_rent(&stay, &changes, &new_start)
    }
  };
  let from_code = stay.room_code.clone();
  let renter_id = stay.renter_id;
  let before = stay_json(&stay);
  let next = tenancies::ActiveModel {
    room_code: Set(to_code.clone()),
    renter_id: Set(renter_id),
    start_date: Set(Some(date)),
    end_date: Set(None),
    monthly_rent: Set(next_rent),
    billing_start_month: Set(new_start),
    billing_end_month: Set(None),
    deposit: Set(stay.deposit),
    occupants: Set(stay.occupants),
    notes: Set(Some(format!("Moved from room {from_code}"))),
    created_by: Set(actor.user_id.to_owned()),
    created_at: Set(now()),
    updated_by: Set(None),
    updated_at: Set(now()),
    ..Default::default()
  };
  let mut active: tenancies::ActiveModel = stay.into();
  active.end_date = Set(Some(date));
  active.billing_end_month = Set(Some(old_end));
  active.updated_by = Set(Some(actor.user_id.to_owned()));
  active.updated_at = Set(now());
  let old = active.update(&w.txn).await.map_err(db_error("end stay"))?;
  let next = next.insert(&w.txn).await.map_err(db_error("insert stay"))?;
  let summary = format!(
    "{name} moved from room {from_code} to room {to_code} on {}",
    date_label(date)
  );
  let mut details = diff(before, stay_json(&old));
  details["renter_name"] = json!(name);
  details["new_stay_id"] = json!(next.id);
  details["new_stay"] = stay_json(&next);
  w.audit("stay.transfer", id, &summary, details).await?;
  w.log("transfer", &summary, Some(&from_code), Some(renter_id))
    .await?;
  w.finish("transfer", summary, Some(&to_code), None).await
}

/// Delete a stay entered by mistake.
pub async fn delete_stay(db: &DatabaseConnection, actor: Actor<'_>, id: i32) -> Result<Msg, Msg> {
  let w = Write::begin(db, actor).await?;
  let stay = find_stay(&w.txn, id).await?;
  let name = renter_name(&w.txn, stay.renter_id).await?;
  let changes = rent_changes_of(&w.txn, std::slice::from_ref(&stay)).await?;
  tenancies::Entity::delete_by_id(id)
    .exec(&w.txn)
    .await
    .map_err(db_error("delete stay"))?;
  let summary = format!(
    "Deleted {name}'s stay in room {} ({})",
    stay.room_code,
    period_label(stay.start_date, stay.end_date)
  );
  let details = json!({
    "renter_name": name,
    "stay": stay_json(&stay),
    "rent_changes": list_json(&changes, rent_change_json),
  });
  w.audit("stay.delete", id, &summary, details).await?;
  w.finish(
    "stay_delete",
    summary,
    Some(&stay.room_code),
    Some(stay.renter_id),
  )
  .await
}

// ---------------------------------------------------------------------------
// Rent changes
// ---------------------------------------------------------------------------

/// Change a stay's rent from `effective_month` on. Setting the same month again
/// replaces that change.
pub async fn set_rent_change(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  tenancy_id: i32,
  effective_month: &str,
  monthly_rent: &str,
  reason: &str,
) -> Result<Msg, Msg> {
  let month = required_month(effective_month, "effective_month")?;
  let rent = required_money(monthly_rent, "new_rent")?;
  let reason = optional_text(reason, REASON_MAX, "reason")?;
  let w = Write::begin(db, actor).await?;
  let stay = find_stay(&w.txn, tenancy_id).await?;
  if month.as_str() < stay.billing_start_month.trim() {
    return Err(msg!(rooms_err_effective_before));
  }
  let name = renter_name(&w.txn, stay.renter_id).await?;
  let existing = rent_changes_of(&w.txn, std::slice::from_ref(&stay))
    .await?
    .into_iter()
    .find(|c| c.effective_month.trim() == month);
  let (change, mut details) = match existing {
    Some(existing) => {
      let before = rent_change_json(&existing);
      let mut active: tenancy_rent_changes::ActiveModel = existing.into();
      active.monthly_rent = Set(rent);
      active.reason = Set(reason);
      let change = active
        .update(&w.txn)
        .await
        .map_err(db_error("update rent change"))?;
      let details = diff(before, rent_change_json(&change));
      (change, details)
    }
    None => {
      let change = tenancy_rent_changes::ActiveModel {
        tenancy_id: Set(tenancy_id),
        effective_month: Set(month.clone()),
        monthly_rent: Set(rent),
        reason: Set(reason),
        created_by: Set(actor.user_id.to_owned()),
        created_at: Set(now()),
        ..Default::default()
      }
      .insert(&w.txn)
      .await
      .map_err(db_error("insert rent change"))?;
      let details = json!({ "before": null, "after": rent_change_json(&change) });
      (change, details)
    }
  };
  let summary = format!(
    "{name}'s rent for room {} is {}/mo from {}",
    stay.room_code,
    inr(rent.into()),
    month_label(&month)
  );
  details["renter_name"] = json!(name);
  details["room_code"] = json!(stay.room_code);
  w.audit("rate_change.set", change.id, &summary, details)
    .await?;
  w.finish(
    "rent_change_set",
    summary,
    Some(&stay.room_code),
    Some(stay.renter_id),
  )
  .await
}

/// Remove a rent change: the rent before it applies again.
pub async fn delete_rent_change(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  id: i32,
) -> Result<Msg, Msg> {
  let w = Write::begin(db, actor).await?;
  let missing = msg!(rooms_err_no_rent_change);
  let change = by_id::<tenancy_rent_changes::Entity>(&w.txn, id, missing).await?;
  let stay = find_stay(&w.txn, change.tenancy_id).await?;
  let name = renter_name(&w.txn, stay.renter_id).await?;
  tenancy_rent_changes::Entity::delete_by_id(id)
    .exec(&w.txn)
    .await
    .map_err(db_error("delete rent change"))?;
  let summary = format!(
    "Removed {name}'s rent change to {}/mo from {} (room {})",
    inr(change.monthly_rent.into()),
    month_label(&change.effective_month),
    stay.room_code
  );
  let details = json!({
    "renter_name": name,
    "room_code": stay.room_code,
    "rent_change": rent_change_json(&change),
  });
  w.audit("rate_change.delete", id, &summary, details).await?;
  w.finish(
    "rent_change_delete",
    summary,
    Some(&stay.room_code),
    Some(stay.renter_id),
  )
  .await
}

// ---------------------------------------------------------------------------
// Overrides and adjustments
// ---------------------------------------------------------------------------

/// `+₹500`, `−₹500`: a signed adjustment.
pub fn signed_inr(amount: i32) -> String {
  let sign = if amount < 0 { '−' } else { '+' };
  format!("{sign}{}", inr(i64::from(amount).abs()))
}

/// `rent override of ₹1,500 for March 2026`, `adjustment of −₹500 for …`.
fn describe_adjustment(kind: AdjustmentKind, amount: i32, month: &str) -> String {
  let what = match kind {
    AdjustmentKind::Override => format!("rent override of {}", inr(amount.into())),
    AdjustmentKind::Adjustment => format!("adjustment of {}", signed_inr(amount)),
  };
  format!("{what} for {}", month_label(month))
}

/// Replace a renter's rent for one month (`override`) or add a signed amount to
/// what they owe for it (`adjustment`).
pub async fn add_adjustment(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  renter_id: i32,
  month: &str,
  kind: &str,
  amount: &str,
  reason: &str,
) -> Result<Msg, Msg> {
  let month = required_month(month, "month")?;
  let kind = AdjustmentKind::parse(kind.trim()).ok_or_else(|| msg!(rooms_err_adjustment_kind))?;
  let amount = match kind {
    AdjustmentKind::Override => required_money(amount, "override_rent")?,
    AdjustmentKind::Adjustment => required_signed_nonzero_money(amount, "adjustment_amount")?,
  };
  let reason = optional_text(reason, REASON_MAX, "reason")?;
  let w = Write::begin(db, actor).await?;
  let name = by_id::<renters::Entity>(&w.txn, renter_id, no_renter())
    .await?
    .name;
  if kind == AdjustmentKind::Override
    && adjustments_of(&w.txn, renter_id)
      .await?
      .iter()
      .any(|a| a.kind == kind && a.month.trim() == month)
  {
    let (month, year) = month_args(&month);
    return Err(msg!(rooms_err_override_exists, month, year));
  }
  let adjustment = renter_adjustments::ActiveModel {
    renter_id: Set(renter_id),
    month: Set(month.clone()),
    kind: Set(kind),
    amount: Set(amount),
    reason: Set(reason),
    created_by: Set(actor.user_id.to_owned()),
    created_at: Set(now()),
    updated_by: Set(None),
    updated_at: Set(now()),
    ..Default::default()
  }
  .insert(&w.txn)
  .await
  .map_err(db_error("insert adjustment"))?;
  let summary = format!(
    "Added {name}'s {}",
    describe_adjustment(kind, amount, &month)
  );
  let details = json!({ "renter_name": name, "adjustment": adjustment_json(&adjustment) });
  w.audit("adjustment.create", adjustment.id, &summary, details)
    .await?;
  w.finish("adjustment_add", summary, None, Some(renter_id))
    .await
}

pub async fn delete_adjustment(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  id: i32,
) -> Result<Msg, Msg> {
  let w = Write::begin(db, actor).await?;
  let missing = msg!(rooms_err_no_adjustment);
  let adjustment = by_id::<renter_adjustments::Entity>(&w.txn, id, missing).await?;
  let name = renter_name(&w.txn, adjustment.renter_id).await?;
  renter_adjustments::Entity::delete_by_id(id)
    .exec(&w.txn)
    .await
    .map_err(db_error("delete adjustment"))?;
  let summary = format!(
    "Deleted {name}'s {}",
    describe_adjustment(adjustment.kind, adjustment.amount, &adjustment.month)
  );
  let details = json!({ "renter_name": name, "adjustment": adjustment_json(&adjustment) });
  w.audit("adjustment.delete", id, &summary, details).await?;
  w.finish(
    "adjustment_delete",
    summary,
    None,
    Some(adjustment.renter_id),
  )
  .await
}

// ---------------------------------------------------------------------------
// Renters
// ---------------------------------------------------------------------------

/// Renter fields as typed; only the name is required.
pub struct RenterInput {
  pub name: String,
  /// The primary number.
  pub phone: String,
  /// Whose or what it is (`Self`, `Wife`, `WhatsApp`).
  pub phone_label: String,
  pub dob: String,
  pub age: String,
  pub address: String,
  pub notes: String,
  /// Dues (`+`) or credit (`-`) from before billing; empty = 0.
  pub opening_balance: String,
}

struct ValidRenter {
  name: String,
  phone: Option<String>,
  /// `None` without a phone.
  phone_label: Option<String>,
  dob: Option<NaiveDate>,
  age: Option<i16>,
  address: Option<String>,
  notes: Option<String>,
  opening_balance: i32,
}

impl RenterInput {
  fn validate(&self) -> Result<ValidRenter, Msg> {
    let dob = optional_date(&self.dob, "dob")?;
    if dob.is_some_and(|d| d > today()) {
      return Err(msg!(rooms_err_dob_future));
    }
    let age = self.age.trim();
    let age = if age.is_empty() {
      None
    } else {
      let value: i16 = age.parse().map_err(|_| msg!(rooms_err_age_whole))?;
      if !(0..=130).contains(&value) {
        return Err(msg!(rooms_err_age_range));
      }
      Some(value)
    };
    let name = required_name(&self.name)?;
    let (phone, phone_label) = labelled_phone(&self.phone, &self.phone_label)?;
    Ok(ValidRenter {
      name,
      phone,
      phone_label,
      dob,
      // The date of birth gives the age; a typed age is only kept without it.
      age: if dob.is_some() { None } else { age },
      address: optional_text(&self.address, ADDRESS_MAX, "address")?,
      notes: optional_text(&self.notes, NOTES_MAX, "notes")?,
      opening_balance: optional_signed_money(&self.opening_balance, "opening_balance")?,
    })
  }
}

/// Add a renter with no room. Returns the new id and a toast description.
pub async fn create_renter(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  input: &RenterInput,
) -> Result<(i32, Msg), Msg> {
  let valid = input.validate()?;
  let w = Write::begin(db, actor).await?;
  let renter = renters::ActiveModel {
    name: Set(valid.name.clone()),
    phone: Set(valid.phone.clone()),
    dob: Set(valid.dob),
    age: Set(valid.age),
    age_on: Set(valid.age.map(|_| today())),
    address: Set(valid.address),
    notes: Set(valid.notes),
    opening_balance: Set(valid.opening_balance),
    created_by: Set(actor.user_id.to_owned()),
    created_at: Set(now()),
    updated_at: Set(now()),
    ..Default::default()
  }
  .insert(&w.txn)
  .await
  .map_err(db_error("insert renter"))?;
  let phones = first_phone(&w, renter.id, valid.phone, valid.phone_label).await?;
  let summary = format!("Added renter {}", valid.name);
  let details = json!({ "renter": renter_phones_json(&renter, &phones) });
  w.audit("renter.create", renter.id, &summary, details)
    .await?;
  let summary = w
    .finish("renter_create", summary, None, Some(renter.id))
    .await?;
  Ok((renter.id, summary))
}

pub async fn update_renter(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  id: i32,
  input: &RenterInput,
) -> Result<Msg, Msg> {
  let valid = input.validate()?;
  let w = Write::begin(db, actor).await?;
  let renter = lock_renter(&w.txn, id).await?;
  let phones = phones_of(&w.txn, id).await?;
  let primary = phones.iter().find(|p| p.is_primary).cloned();
  let mut changes = Vec::new();
  if renter.name != valid.name {
    changes.push(format!("name (was {})", renter.name));
  }
  let primary_phone = primary.as_ref().map(|p| &p.phone);
  if renter.phone != valid.phone || primary_phone != valid.phone.as_ref() {
    changes.push("phone".to_owned());
  }
  // Without a phone its label goes too, which is no change of its own.
  let primary_label = primary.as_ref().and_then(|p| p.label.as_ref());
  if valid.phone.is_some() && primary_label != valid.phone_label.as_ref() {
    changes.push("phone label".to_owned());
  }
  if renter.dob != valid.dob {
    changes.push("date of birth".to_owned());
  }
  if renter.age != valid.age {
    changes.push("age".to_owned());
  }
  if renter.address != valid.address {
    changes.push("address".to_owned());
  }
  if renter.notes != valid.notes {
    changes.push("notes".to_owned());
  }
  if renter.opening_balance != valid.opening_balance {
    changes.push(format!(
      "opening balance {} (was {})",
      inr(valid.opening_balance.into()),
      inr(renter.opening_balance.into())
    ));
  }
  if changes.is_empty() {
    return Ok(msg!(rooms_nothing_changed));
  }
  // Keep when the age was entered unless the age itself changed.
  let age_on = match valid.age {
    None => None,
    Some(age) if renter.age == Some(age) => renter.age_on.or(Some(today())),
    Some(_) => Some(today()),
  };
  let before = renter_phones_json(&renter, &phones);
  set_primary_details(&w, id, primary, valid.phone, valid.phone_label).await?;
  let mut active: renters::ActiveModel = renter.into();
  active.name = Set(valid.name.clone());
  active.dob = Set(valid.dob);
  active.age = Set(valid.age);
  active.age_on = Set(age_on);
  active.address = Set(valid.address);
  active.notes = Set(valid.notes);
  active.opening_balance = Set(valid.opening_balance);
  active.updated_at = Set(now());
  active
    .update(&w.txn)
    .await
    .map_err(db_error("update renter"))?;
  let (renter, phones) = sync_primary_phone(&w.txn, id).await?;
  let summary = format!("Updated {}: {}", valid.name, changes.join(", "));
  let details = diff(before, renter_phones_json(&renter, &phones));
  w.audit("renter.update", id, &summary, details).await?;
  w.finish("renter_update", summary, None, Some(id)).await
}

/// The files matching `filter`.
async fn files_where(
  db: &impl ConnectionTrait,
  filter: impl IntoCondition,
) -> Result<Vec<renter_files::Model>, Msg> {
  let files = renter_files::Entity::find().filter(filter).all(db).await;
  files.map_err(db_error("load files"))
}

fn object_keys(files: Vec<renter_files::Model>) -> Vec<String> {
  files.into_iter().map(|f| f.object_key).collect()
}

/// Delete a renter nothing is linked to: no stays (past ones included),
/// payments, adjustments, documents or files.
pub async fn delete_renter(db: &DatabaseConnection, actor: Actor<'_>, id: i32) -> Result<Msg, Msg> {
  let w = Write::begin(db, actor).await?;
  // Locked, so that nothing can be linked between the checks and the delete
  // (documents and files would be deleted along).
  let renter = lock_renter(&w.txn, id).await?;
  let blockers = LinkedRecords {
    stays: tenancies::Entity::find()
      .filter(tenancies::Column::RenterId.eq(id))
      .count(&w.txn)
      .await
      .map_err(db_error("count stays"))?,
    payments: payment_count(&w.txn, id).await?,
    adjustments: renter_adjustments::Entity::find()
      .filter(renter_adjustments::Column::RenterId.eq(id))
      .count(&w.txn)
      .await
      .map_err(db_error("count adjustments"))?,
    documents: renter_documents::Entity::find()
      .filter(renter_documents::Column::RenterId.eq(id))
      .count(&w.txn)
      .await
      .map_err(db_error("count documents"))?,
    files: renter_files::Entity::find()
      .filter(renter_files::Column::RenterId.eq(id))
      .count(&w.txn)
      .await
      .map_err(db_error("count files"))?,
    opening_balance: renter.opening_balance,
  }
  .blockers();
  if !blockers.is_empty() {
    let name = renter.name.clone();
    let list = Msg::join(blockers);
    return Err(Msg::new(move |locale| {
      tr_in!(
        locale,
        rooms_err_cannot_delete,
        name: name.as_str(),
        list: list.in_locale(locale),
      )
    }));
  }
  // Phone numbers are part of the profile: they don't block it and go along.
  let phones = phones_of(&w.txn, id).await?;
  renters::Entity::delete_by_id(id)
    .exec(&w.txn)
    .await
    .map_err(db_error("delete renter"))?;
  let summary = format!("Deleted renter {}", renter.name);
  let details = json!({ "renter": renter_phones_json(&renter, &phones) });
  w.audit("renter.delete", id, &summary, details).await?;
  w.finish("renter_delete", summary, None, Some(id)).await
}

// ---------------------------------------------------------------------------
// Phone numbers
// ---------------------------------------------------------------------------

/// Phone numbers per renter at most.
pub const PHONES_PER_RENTER: usize = 10;

/// A phone number as typed; the label may be empty.
pub struct PhoneInput {
  pub phone: String,
  pub label: String,
  /// Make it the primary number. `false` never takes that away: another number
  /// has to become the primary one instead.
  pub is_primary: bool,
}

impl PhoneInput {
  fn validate(&self) -> Result<(String, Option<String>), Msg> {
    let (phone, label) = labelled_phone(&self.phone, &self.label)?;
    let phone = phone.ok_or_else(|| msg!(rooms_err_phone_required))?;
    Ok((phone, label))
  }
}

/// An optional phone number with its optional label, which is dropped without one.
fn labelled_phone(phone: &str, label: &str) -> Result<(Option<String>, Option<String>), Msg> {
  let phone = optional_phone(phone)?;
  let label = optional_text(label, LABEL_MAX, "phone_label")?;
  let label = label.filter(|_| phone.is_some());
  Ok((phone, label))
}

/// `98765 43210 (Wife)`
pub fn phone_text(phone: &str, label: Option<&str>) -> String {
  match label {
    Some(label) => format!("{phone} ({label})"),
    None => phone.to_owned(),
  }
}

/// Matching phone numbers, primary ones first.
async fn phones_where(
  db: &impl ConnectionTrait,
  filter: impl IntoCondition,
) -> Result<Vec<renter_phones::Model>, Msg> {
  renter_phones::Entity::find()
    .filter(filter)
    .order_by_desc(renter_phones::Column::IsPrimary)
    .order_by_asc(renter_phones::Column::Id)
    .all(db)
    .await
    .map_err(db_error("load phones"))
}

/// A renter's phone numbers, the primary one first.
async fn phones_of(
  db: &impl ConnectionTrait,
  renter_id: i32,
) -> Result<Vec<renter_phones::Model>, Msg> {
  phones_where(db, renter_phones::Column::RenterId.eq(renter_id)).await
}

/// The renter, locked until the transaction ends. Everything that changes phone
/// numbers takes this lock first, so two changes can't both set a primary one.
async fn lock_renter(txn: &DatabaseTransaction, id: i32) -> Result<renters::Model, Msg> {
  renters::Entity::find_by_id(id)
    .lock_exclusive()
    .one(txn)
    .await
    .map_err(db_error("load renter"))?
    .ok_or_else(no_renter)
}

/// A phone number and its renter (locked). The number is read again after waiting
/// for the lock: it may have changed or be gone by then.
async fn lock_phone(
  txn: &DatabaseTransaction,
  id: i32,
) -> Result<(renters::Model, renter_phones::Model), Msg> {
  let found = by_id::<renter_phones::Entity>(txn, id, no_phone()).await?;
  let renter = lock_renter(txn, found.renter_id).await?;
  let phone = by_id::<renter_phones::Entity>(txn, id, no_phone()).await?;
  Ok((renter, phone))
}

/// The number that is, or should become, the primary one: the earliest without one.
fn primary_choice(phones: &[renter_phones::Model]) -> Option<&renter_phones::Model> {
  phones
    .iter()
    .find(|p| p.is_primary)
    .or_else(|| phones.iter().min_by_key(|p| p.id))
}

/// Call after any change to a renter's phone numbers: makes the earliest one
/// primary if none is, and copies the primary number to `renters.phone`. Returns
/// the renter and their numbers as they are now.
async fn sync_primary_phone(
  txn: &DatabaseTransaction,
  renter_id: i32,
) -> Result<(renters::Model, Vec<renter_phones::Model>), Msg> {
  let renter = lock_renter(txn, renter_id).await?;
  let mut phones = phones_of(txn, renter_id).await?;
  if let Some(next) = primary_choice(&phones).filter(|p| !p.is_primary) {
    promote(txn, next.clone()).await?;
    phones = phones_of(txn, renter_id).await?;
  }
  let mut active: renters::ActiveModel = renter.into();
  active.phone = Set(primary_choice(&phones).map(|p| p.phone.clone()));
  active.updated_at = Set(now());
  let renter = active
    .update(txn)
    .await
    .map_err(db_error("update renter phone"))?;
  Ok((renter, phones))
}

/// Leave the renter without a primary number, to make room for another one:
/// there can never be two, not even within a transaction.
async fn demote_primary(txn: &DatabaseTransaction, renter_id: i32) -> Result<(), Msg> {
  renter_phones::Entity::update_many()
    .set(renter_phones::ActiveModel {
      is_primary: Set(false),
      updated_at: Set(now()),
      ..Default::default()
    })
    .filter(renter_phones::Column::RenterId.eq(renter_id))
    .filter(renter_phones::Column::IsPrimary.eq(true))
    .exec(txn)
    .await
    .map_err(db_error("demote primary phone"))?;
  Ok(())
}

/// Make a number primary. The renter must have no primary one at this point.
async fn promote(
  txn: &DatabaseTransaction,
  phone: renter_phones::Model,
) -> Result<renter_phones::Model, Msg> {
  let mut active: renter_phones::ActiveModel = phone.into();
  active.is_primary = Set(true);
  active.updated_at = Set(now());
  active
    .update(txn)
    .await
    .map_err(db_error("set primary phone"))
}

async fn insert_phone(
  w: &Write<'_>,
  renter_id: i32,
  phone: String,
  label: Option<String>,
  is_primary: bool,
) -> Result<renter_phones::Model, Msg> {
  renter_phones::ActiveModel {
    renter_id: Set(renter_id),
    phone: Set(phone),
    label: Set(label),
    is_primary: Set(is_primary),
    created_by: Set(w.actor.user_id.to_owned()),
    created_at: Set(now()),
    updated_at: Set(now()),
    ..Default::default()
  }
  .insert(&w.txn)
  .await
  .map_err(db_error("insert phone"))
}

/// The primary number of a renter just added, if one was given.
async fn first_phone(
  w: &Write<'_>,
  renter_id: i32,
  phone: Option<String>,
  label: Option<String>,
) -> Result<Vec<renter_phones::Model>, Msg> {
  Ok(match phone {
    Some(phone) => vec![insert_phone(w, renter_id, phone, label, true).await?],
    None => Vec::new(),
  })
}

/// The primary number as edited in the renter's details: changed, added, or (when
/// `phone` is empty) removed. [`sync_primary_phone`] has to follow.
async fn set_primary_details(
  w: &Write<'_>,
  renter_id: i32,
  primary: Option<renter_phones::Model>,
  phone: Option<String>,
  label: Option<String>,
) -> Result<(), Msg> {
  match (primary, phone) {
    (Some(primary), Some(phone)) => {
      if primary.phone != phone || primary.label != label {
        let mut active: renter_phones::ActiveModel = primary.into();
        active.phone = Set(phone);
        active.label = Set(label);
        active.updated_at = Set(now());
        active
          .update(&w.txn)
          .await
          .map_err(db_error("update phone"))?;
      }
    }
    (None, Some(phone)) => {
      insert_phone(w, renter_id, phone, label, true).await?;
    }
    (Some(primary), None) => {
      renter_phones::Entity::delete_by_id(primary.id)
        .exec(&w.txn)
        .await
        .map_err(db_error("delete phone"))?;
    }
    (None, None) => {}
  }
  Ok(())
}

/// Add a number. The first one is always the primary one.
pub async fn add_phone(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  renter_id: i32,
  input: &PhoneInput,
) -> Result<Msg, Msg> {
  let (phone, label) = input.validate()?;
  let w = Write::begin(db, actor).await?;
  let name = lock_renter(&w.txn, renter_id).await?.name;
  let phones = phones_of(&w.txn, renter_id).await?;
  if phones.len() >= PHONES_PER_RENTER {
    return Err(msg!(
      rooms_err_phones_max,
      max: PHONES_PER_RENTER
    ));
  }
  let is_primary = input.is_primary || phones.is_empty();
  if is_primary {
    demote_primary(&w.txn, renter_id).await?;
  }
  let row = insert_phone(&w, renter_id, phone, label, is_primary).await?;
  sync_primary_phone(&w.txn, renter_id).await?;
  let summary = format!(
    "Added {name}'s {} {}",
    if is_primary { "primary phone" } else { "phone" },
    phone_text(&row.phone, row.label.as_deref())
  );
  let details = json!({ "renter_name": name, "phone": phone_json(&row) });
  w.audit("phone.add", row.id, &summary, details).await?;
  w.finish("phone_add", summary, None, Some(renter_id)).await
}

pub async fn update_phone(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  id: i32,
  input: &PhoneInput,
) -> Result<Msg, Msg> {
  let (phone, label) = input.validate()?;
  let w = Write::begin(db, actor).await?;
  let (renter, row) = lock_phone(&w.txn, id).await?;
  let promoted = input.is_primary && !row.is_primary;
  if row.phone == phone && row.label == label && !promoted {
    return Ok(msg!(rooms_nothing_changed));
  }
  if promoted {
    demote_primary(&w.txn, renter.id).await?;
  }
  let before = phone_json(&row);
  let was = phone_text(&row.phone, row.label.as_deref());
  let is_primary = row.is_primary || promoted;
  let mut active: renter_phones::ActiveModel = row.into();
  active.phone = Set(phone);
  active.label = Set(label);
  active.is_primary = Set(is_primary);
  active.updated_at = Set(now());
  let row = active
    .update(&w.txn)
    .await
    .map_err(db_error("update phone"))?;
  sync_primary_phone(&w.txn, renter.id).await?;
  let text = phone_text(&row.phone, row.label.as_deref());
  let mut summary = format!("Updated {}'s phone {text}", renter.name);
  if was != text {
    summary.push_str(&format!(", was {was}"));
  }
  if promoted {
    summary.push_str(", now the primary number");
  }
  let mut details = diff(before, phone_json(&row));
  details["renter_name"] = json!(renter.name);
  w.audit("phone.update", id, &summary, details).await?;
  w.finish("phone_update", summary, None, Some(renter.id))
    .await
}

pub async fn set_primary_phone(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  id: i32,
) -> Result<Msg, Msg> {
  let w = Write::begin(db, actor).await?;
  let (renter, row) = lock_phone(&w.txn, id).await?;
  if row.is_primary {
    return Ok(msg!(rooms_already_primary));
  }
  let phones = phones_of(&w.txn, renter.id).await?;
  let previous = phones.iter().find(|p| p.is_primary).map(phone_json);
  demote_primary(&w.txn, renter.id).await?;
  let before = phone_json(&row);
  let row = promote(&w.txn, row).await?;
  sync_primary_phone(&w.txn, renter.id).await?;
  let summary = format!(
    "Set {}'s primary phone to {}",
    renter.name,
    phone_text(&row.phone, row.label.as_deref())
  );
  let mut details = diff(before, phone_json(&row));
  details["renter_name"] = json!(renter.name);
  details["previous_primary"] = json!(previous);
  w.audit("phone.set_primary", id, &summary, details).await?;
  w.finish("phone_primary", summary, None, Some(renter.id))
    .await
}

/// Delete a number. If it was the primary one, the earliest left takes over.
pub async fn delete_phone(db: &DatabaseConnection, actor: Actor<'_>, id: i32) -> Result<Msg, Msg> {
  let w = Write::begin(db, actor).await?;
  let (renter, row) = lock_phone(&w.txn, id).await?;
  renter_phones::Entity::delete_by_id(id)
    .exec(&w.txn)
    .await
    .map_err(db_error("delete phone"))?;
  let (_, left) = sync_primary_phone(&w.txn, renter.id).await?;
  let promoted = left.iter().find(|p| p.is_primary && row.is_primary);
  let mut summary = format!(
    "Removed {}'s phone {}",
    renter.name,
    phone_text(&row.phone, row.label.as_deref())
  );
  if let Some(next) = promoted {
    summary.push_str(&format!(", {} is now the primary number", next.phone));
  }
  let details = json!({
    "renter_name": renter.name,
    "phone": phone_json(&row),
    "new_primary": promoted.map(phone_json),
  });
  w.audit("phone.delete", id, &summary, details).await?;
  w.finish("phone_delete", summary, None, Some(renter.id))
    .await
}

// ---------------------------------------------------------------------------
// Documents and files
// ---------------------------------------------------------------------------

pub struct DocumentInput {
  pub doc_type: String,
  pub label: String,
  pub number: String,
}

/// Add a document (its files are uploaded next).
pub async fn add_document(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  renter_id: i32,
  input: &DocumentInput,
) -> Result<Msg, Msg> {
  let doc_type =
    DocumentType::parse(input.doc_type.trim()).ok_or_else(|| msg!(rooms_err_document_type))?;
  let label = optional_text(&input.label, LABEL_MAX, "name")?;
  if doc_type == DocumentType::Other && label.is_none() {
    return Err(msg!(rooms_err_document_name));
  }
  let number = optional_text(&input.number, LABEL_MAX, "number")?;
  let w = Write::begin(db, actor).await?;
  let name = by_id::<renters::Entity>(&w.txn, renter_id, no_renter())
    .await?
    .name;
  let doc = renter_documents::ActiveModel {
    renter_id: Set(renter_id),
    doc_type: Set(doc_type),
    label: Set(label.clone()),
    number: Set(number),
    created_by: Set(actor.user_id.to_owned()),
    created_at: Set(now()),
    ..Default::default()
  }
  .insert(&w.txn)
  .await
  .map_err(db_error("insert document"))?;
  let title = document_title(doc_type, label.as_deref());
  let summary = format!("Added {title} for {name}");
  let details = json!({ "renter_name": name, "document": document_json(&doc) });
  w.audit("document.add", doc.id, &summary, details).await?;
  w.finish("document_add", summary, None, Some(renter_id))
    .await
}

/// `Aadhaar`, or the label for "other" documents.
/// [`document_title`] in the request's language, for pages.
pub fn document_name(cx: &Cx, doc_type: DocumentType, label: Option<&str>) -> String {
  let kind = tr!(cx, document_type, kind: doc_type.slug());
  match (doc_type, label) {
    (DocumentType::Other, Some(label)) => label.to_owned(),
    (_, Some(label)) => format!("{kind} ({label})"),
    (_, None) => kind,
  }
}

/// `Aadhaar (front)`, or the name of an `Other` document, in English for the
/// activity log.
pub fn document_title(doc_type: DocumentType, label: Option<&str>) -> String {
  match (doc_type, label) {
    (DocumentType::Other, Some(label)) => label.to_owned(),
    (t, Some(label)) => format!("{} ({label})", t.label()),
    (t, None) => t.label().to_owned(),
  }
}

/// Delete a document with its files. Returns the keys to delete.
pub async fn delete_document(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  id: i32,
) -> Result<(Msg, Vec<String>), Msg> {
  let w = Write::begin(db, actor).await?;
  let doc = by_id::<renter_documents::Entity>(&w.txn, id, no_document()).await?;
  let files = files_where(&w.txn, renter_files::Column::DocumentId.eq(id)).await?;
  renter_documents::Entity::delete_by_id(id)
    .exec(&w.txn)
    .await
    .map_err(db_error("delete document"))?;
  let name = renter_name(&w.txn, doc.renter_id).await?;
  let summary = format!(
    "Deleted {} of {name}",
    document_title(doc.doc_type, doc.label.as_deref())
  );
  let details = json!({
    "renter_name": name,
    "document": document_json(&doc),
    "files": list_json(&files, file_json),
  });
  w.audit("document.delete", id, &summary, details).await?;
  Ok((
    w.finish("document_delete", summary, None, Some(doc.renter_id))
      .await?,
    object_keys(files),
  ))
}

/// Where an upload goes: the renter's photo or a document's files.
pub struct UploadTarget {
  pub renter_id: i32,
  pub document_id: Option<i32>,
}

/// Check that the renter (and document, if any) exist and belong together.
pub async fn check_target(db: &DatabaseConnection, target: &UploadTarget) -> Result<(), Msg> {
  let renter = renters::Entity::find_by_id(target.renter_id)
    .one(db)
    .await
    .map_err(db_error("load renter"))?;
  if renter.is_none() {
    return Err(no_renter());
  }
  if let Some(doc_id) = target.document_id {
    let doc = renter_documents::Entity::find_by_id(doc_id)
      .one(db)
      .await
      .map_err(db_error("load document"))?;
    if doc.is_none_or(|d| d.renter_id != target.renter_id) {
      return Err(no_document());
    }
  }
  Ok(())
}

/// Files per document at most.
pub const FILES_PER_DOCUMENT: u64 = 10;

/// Record an uploaded object. A new photo replaces the old one; the replaced
/// keys are returned for deletion.
pub async fn add_file(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  target: &UploadTarget,
  key: &str,
  content_type: &str,
  size: usize,
) -> Result<(Msg, Vec<String>), Msg> {
  let w = Write::begin(db, actor).await?;
  let name = renter_name(&w.txn, target.renter_id).await?;
  let mut replaced: Vec<renter_files::Model> = Vec::new();
  let summary = match target.document_id {
    None => {
      let photos = Condition::all()
        .add(renter_files::Column::RenterId.eq(target.renter_id))
        .add(renter_files::Column::DocumentId.is_null());
      replaced = files_where(&w.txn, photos).await?;
      for photo in &replaced {
        renter_files::Entity::delete_by_id(photo.id)
          .exec(&w.txn)
          .await
          .map_err(db_error("delete photo"))?;
      }
      format!("Set {name}'s photo")
    }
    Some(doc_id) => {
      let doc = by_id::<renter_documents::Entity>(&w.txn, doc_id, no_document()).await?;
      let count = renter_files::Entity::find()
        .filter(renter_files::Column::DocumentId.eq(doc_id))
        .count(&w.txn)
        .await
        .map_err(db_error("count files"))?;
      if count >= FILES_PER_DOCUMENT {
        return Err(msg!(
          rooms_err_files_max,
          max: FILES_PER_DOCUMENT
        ));
      }
      format!(
        "Added a file to {name}'s {}",
        document_title(doc.doc_type, doc.label.as_deref())
      )
    }
  };
  let file = renter_files::ActiveModel {
    renter_id: Set(target.renter_id),
    document_id: Set(target.document_id),
    object_key: Set(key.to_owned()),
    content_type: Set(content_type.to_owned()),
    size_bytes: Set(i32::try_from(size).unwrap_or(i32::MAX)),
    created_by: Set(actor.user_id.to_owned()),
    created_at: Set(now()),
    ..Default::default()
  }
  .insert(&w.txn)
  .await
  .map_err(db_error("insert file"))?;
  let action = if target.document_id.is_some() {
    "file_add"
  } else {
    "photo_set"
  };
  let details = json!({
    "renter_name": name,
    "file": file_json(&file),
    "replaced": list_json(&replaced, file_json),
  });
  w.audit("file.add", file.id, &summary, details).await?;
  Ok((
    w.finish(action, summary, None, Some(target.renter_id))
      .await?,
    object_keys(replaced),
  ))
}

/// Delete one file (a document page or the photo). Returns the keys to delete.
pub async fn delete_file(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  id: i32,
) -> Result<(Msg, Vec<String>), Msg> {
  let w = Write::begin(db, actor).await?;
  let file = by_id::<renter_files::Entity>(&w.txn, id, msg!(rooms_err_no_file)).await?;
  renter_files::Entity::delete_by_id(id)
    .exec(&w.txn)
    .await
    .map_err(db_error("delete file"))?;
  let name = renter_name(&w.txn, file.renter_id).await?;
  let (action, summary) = match file.document_id {
    None => ("photo_remove", format!("Removed {name}'s photo")),
    Some(doc_id) => {
      let title = renter_documents::Entity::find_by_id(doc_id)
        .one(&w.txn)
        .await
        .map_err(db_error("load document"))?
        .map_or_else(
          || "document".to_owned(),
          |d| document_title(d.doc_type, d.label.as_deref()),
        );
      (
        "file_delete",
        format!("Removed a file from {name}'s {title}"),
      )
    }
  };
  let details = json!({ "renter_name": name, "file": file_json(&file) });
  w.audit("file.delete", id, &summary, details).await?;
  let summary = w
    .finish(action, summary, None, Some(file.renter_id))
    .await?;
  Ok((summary, vec![file.object_key]))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
  }

  #[test]
  fn ages() {
    assert_eq!(years_between(d("2000-05-10"), d("2026-05-09")), 25);
    assert_eq!(years_between(d("2000-05-10"), d("2026-05-10")), 26);
    let mut renter = renters::Model {
      id: 1,
      name: "A".into(),
      phone: None,
      dob: None,
      age: Some(30),
      age_on: Some(d("2024-01-01")),
      address: None,
      notes: None,
      opening_balance: 0,
      created_by: "u".into(),
      created_at: now(),
      updated_at: now(),
    };
    assert_eq!(current_age(&renter, d("2026-06-01")), Some(32));
    renter.dob = Some(d("1990-12-31"));
    assert_eq!(current_age(&renter, d("2026-06-01")), Some(35));
  }

  #[test]
  fn parsing() {
    assert_eq!(
      optional_phone(" 98765 43210 ").unwrap().as_deref(),
      Some("98765 43210")
    );
    assert_eq!(
      optional_phone("+91-98765-43210").unwrap().as_deref(),
      Some("+91-98765-43210")
    );
    assert!(optional_phone("12ab").is_err());
    assert!(optional_phone("123").is_err());
    assert_eq!(optional_phone("").unwrap(), None);
    assert_eq!(optional_money("₹5,000", "rent").unwrap(), Some(5000));
    assert!(optional_money("-5", "rent").is_err());
    assert_eq!(optional_money(" ", "rent").unwrap(), None);
    assert_eq!(optional_occupants("3").unwrap(), Some(3));
    assert!(optional_occupants("0").is_err());
    assert_eq!(valid_code("03").as_deref(), Some("03"));
    assert_eq!(valid_code("012").as_deref(), Some("012"));
    assert_eq!(valid_code("1"), None);
    assert_eq!(valid_code("1a"), None);
    assert_eq!(optional_date("", "date").unwrap(), None);
    assert!(optional_date("2026-13-01", "date").is_err());
  }

  #[test]
  fn money() {
    let rent = |raw: &str| required_money(raw, "monthly_rent").map_err(|e| e.english());
    assert_eq!(rent(" ₹5,000 "), Ok(5000));
    assert_eq!(rent("₹ 1,00,000"), Ok(100_000));
    assert_eq!(rent("0"), Ok(0));
    assert_eq!(rent("10000000"), Ok(MONEY_MAX));
    for empty in ["", "  ", "₹"] {
      assert_eq!(rent(empty), Err("Enter the Monthly rent".to_owned()));
    }
    assert_eq!(
      rent("-1").unwrap_err(),
      "Monthly rent must be between ₹0 and ₹1,00,00,000"
    );
    for bad in ["10000001", "99999999999999999999", "12.5", "abc", "₹-5"] {
      assert!(rent(bad).is_err(), "{bad}");
    }
  }

  #[test]
  fn signed_money() {
    let opening = |raw: &str| optional_signed_money(raw, "opening_balance");
    for (raw, value) in [
      ("", 0),
      ("₹", 0),
      ("0", 0),
      ("-₹500", -500),
      ("-500", -500),
      ("- 500", -500),
      ("+500", 500),
      ("+₹1,500", 1500),
      ("1,500", 1500),
      ("₹1500", 1500),
      ("-10000000", -MONEY_MAX),
    ] {
      assert_eq!(opening(raw), Ok(value), "{raw}");
    }
    for bad in [
      "-",
      "+",
      "--5",
      "+-5",
      "-₹-5",
      "-10000001",
      "10000001",
      "5x",
    ] {
      assert!(opening(bad).is_err(), "{bad}");
    }

    let adjustment = |raw: &str| required_signed_nonzero_money(raw, "adjustment_amount");
    assert_eq!(adjustment("-₹2,000"), Ok(-2000));
    assert_eq!(adjustment("300"), Ok(300));
    for bad in ["", "0", "-0", "-", "-10000001", "10000001"] {
      assert!(adjustment(bad).is_err(), "{bad}");
    }
    assert_eq!(
      (signed_inr(1500), signed_inr(-1500)),
      ("+₹1,500".into(), "−₹1,500".into())
    );
  }

  #[test]
  fn months() {
    let month = |raw: &str| required_month(raw, "billing_start").map_err(|e| e.english());
    assert_eq!(month(" 2026-12 "), Ok("2026-12".to_owned()));
    assert_eq!(month("2000-01"), Ok("2000-01".to_owned()));
    assert_eq!(month("2100-12"), Ok("2100-12".to_owned()));
    assert_eq!(month(" "), Err("Enter the billing start month".to_owned()));
    for bad in [
      "2026-13", "2026-00", "1999-12", "2101-01", "2026-1", "Dec 2026",
    ] {
      assert_eq!(
        month(bad),
        Err("Enter a valid billing start month".to_owned()),
        "{bad}"
      );
    }
    assert_eq!(optional_month("", "month"), Ok(None));
    assert_eq!(
      optional_month("2027-01", "month"),
      Ok(Some("2027-01".to_owned()))
    );
    assert!(optional_month("x", "month").is_err());
  }

  #[test]
  fn transfers_bill_no_month_twice() {
    let months = |date: &str, old_start: &str, old_end: &str, new_start: &str| {
      transfer_months(d(date), old_start, old_end, new_start)
    };
    let ok = |end: &str, start: &str| Ok((end.to_owned(), start.to_owned()));
    // The month of the move goes to the new room.
    assert_eq!(
      months("2027-03-15", "2026-12", "", ""),
      ok("2027-02", "2027-03")
    );
    assert_eq!(
      months("2027-01-02", "2026-12 ", "", ""),
      ok("2026-12", "2027-01")
    );
    // Unless the old room was only billed from that month (or later).
    assert_eq!(
      months("2027-03-15", "2027-03", "", ""),
      ok("2027-03", "2027-04")
    );
    assert_eq!(
      months("2027-03-15", "2027-05", "", ""),
      ok("2027-05", "2027-06")
    );
    // One month given: the other follows.
    assert_eq!(
      months("2027-03-15", "2026-12", "2027-03", ""),
      ok("2027-03", "2027-04")
    );
    assert_eq!(
      months("2027-03-15", "2026-12", "2027-01", ""),
      ok("2027-01", "2027-03")
    );
    assert_eq!(
      months("2027-03-15", "2026-12", "", "2027-04"),
      ok("2027-03", "2027-04")
    );
    assert!(months("2027-03-15", "2027-03", "", "2027-03").is_err());
    // Both given: as typed.
    assert_eq!(
      months("2027-03-15", "2027-03", "2027-03", "2027-03"),
      ok("2027-03", "2027-03")
    );
    assert_eq!(
      months("2027-03-15", "2027-03", "2027-02", ""),
      Err(billing_order())
    );
    assert!(months("1950-03-15", "2026-12", "", "").is_err());
  }

  #[test]
  fn audit_details() {
    for action in [
      "stay.transfer",
      "rate_change.set",
      "adjustment.create",
      "room.update",
      "phone.set_primary",
    ] {
      let kind = entity_type(action);
      assert!(audit::ENTITY_TYPES.contains(&kind), "{action}");
    }
    let details = diff(
      json!({ "rent": 2000, "notes": null }),
      json!({ "rent": 2200, "notes": null }),
    );
    assert_eq!(details["changed"], json!(["rent"]));
    assert_eq!(details["before"]["rent"], 2000);
    assert_eq!(details["after"]["rent"], 2200);
  }

  #[test]
  fn document_numbers_are_masked() {
    assert_eq!(mask_doc_number(None), None);
    for (number, masked) in [
      ("1234 5678 9012", "••••9012"),
      ("ABCDE1234F", "••••34F"),
      ("12345", "••••5"),
      ("1234", "••••"),
      ("7", "••••"),
      ("आधार१२३४", "••••३४"),
    ] {
      assert_eq!(mask_doc_number(Some(number)).as_deref(), Some(masked));
    }
    let doc = renter_documents::Model {
      id: 1,
      renter_id: 1,
      doc_type: DocumentType::Aadhaar,
      label: None,
      number: Some("1234 5678 9012".into()),
      created_by: "u".into(),
      created_at: now(),
    };
    assert_eq!(document_json(&doc)["number"], "••••9012");
  }

  #[test]
  fn linked_records_block_deleting() {
    let none = LinkedRecords {
      stays: 0,
      payments: 0,
      adjustments: 0,
      documents: 0,
      files: 0,
      opening_balance: 0,
    };
    assert!(none.blockers().is_empty());
    let some = LinkedRecords {
      stays: 2,
      payments: 1,
      files: 3,
      ..none
    };
    assert_eq!(
      some.blockers(),
      ["2 stays", "1 payment", "3 uploaded files"]
    );
    let rest = LinkedRecords {
      adjustments: 1,
      documents: 1,
      opening_balance: 5000,
      ..none
    };
    assert_eq!(
      rest.blockers(),
      ["1 adjustment", "1 document", "₹5,000 opening balance"]
    );
  }

  #[test]
  fn labels() {
    assert_eq!(period_label(None, None), "Before records – now");
    assert_eq!(
      period_label(Some(d("2026-03-05")), Some(d("2026-04-01"))),
      "5 Mar 2026 – 1 Apr 2026"
    );
    assert_eq!(document_title(DocumentType::Aadhaar, None), "Aadhaar");
    assert_eq!(
      document_title(DocumentType::Other, Some("Driving licence")),
      "Driving licence"
    );
  }

  #[test]
  fn renter_input_drops_age_when_dob_given() {
    let input = RenterInput {
      name: " Ravi ".into(),
      phone: "".into(),
      phone_label: " Wife ".into(),
      dob: "1990-01-01".into(),
      age: "40".into(),
      address: " 12 Station Road, Patna ".into(),
      notes: "".into(),
      opening_balance: "-₹1,500".into(),
    };
    let valid = input.validate().unwrap();
    assert_eq!(valid.name, "Ravi");
    assert_eq!(valid.age, None);
    assert_eq!(valid.address.as_deref(), Some("12 Station Road, Patna"));
    // A label means nothing without a number.
    assert_eq!((valid.phone, valid.phone_label), (None, None));
    assert_eq!(valid.opening_balance, -1500);
    assert!(
      RenterInput {
        name: " ".into(),
        phone: "".into(),
        phone_label: "".into(),
        dob: "".into(),
        age: "".into(),
        address: "".into(),
        notes: "".into(),
        opening_balance: "".into(),
      }
      .validate()
      .is_err()
    );
    assert!(
      RenterInput {
        name: "Ravi".into(),
        phone: "".into(),
        phone_label: "".into(),
        dob: "".into(),
        age: "".into(),
        address: "x".repeat(ADDRESS_MAX + 1),
        notes: "".into(),
        opening_balance: "".into(),
      }
      .validate()
      .is_err()
    );
  }

  #[test]
  fn phone_input() {
    let input = |phone: &str, label: &str| {
      PhoneInput {
        phone: phone.into(),
        label: label.into(),
        is_primary: false,
      }
      .validate()
      .map_err(|e| e.english())
    };
    assert_eq!(
      input(" 98765  43210 ", " Wife "),
      Ok(("98765 43210".into(), Some("Wife".into())))
    );
    assert_eq!(input("9876543210", " "), Ok(("9876543210".into(), None)));
    assert_eq!(input(" ", "Wife"), Err("Enter a phone number".to_owned()));
    assert_eq!(
      input("12ab", ""),
      Err("Enter a valid phone number".to_owned())
    );
    // Characters, not bytes.
    let longest = "प".repeat(LABEL_MAX);
    assert_eq!(
      input("9876543210", &longest),
      Ok(("9876543210".into(), Some(longest.clone())))
    );
    assert_eq!(
      input("9876543210", &format!("{longest}प")),
      Err("Phone label is too long (at most 60 characters)".to_owned())
    );
  }

  /// One message built from others, in both languages.
  #[test]
  fn delete_blockers_are_listed() {
    let linked = LinkedRecords {
      stays: 2,
      payments: 1,
      adjustments: 0,
      documents: 0,
      files: 1,
      opening_balance: 5_000,
    };
    let list = Msg::join(linked.blockers());
    assert_eq!(
      list,
      "2 stays, 1 payment, 1 uploaded file, ₹5,000 opening balance"
    );
    let hindi = list.in_locale(&lang::Lang::Hi.locale());
    assert!(hindi.starts_with("2 निवास, 1 भुगतान"), "{hindi}");
  }

  #[test]
  fn phone_texts() {
    assert_eq!(phone_text("98765 43210", None), "98765 43210");
    assert_eq!(
      phone_text("98765 43210", Some("Wife")),
      "98765 43210 (Wife)"
    );
  }

  #[test]
  fn earliest_phone_becomes_primary() {
    let phone = |id: i32, is_primary: bool| renter_phones::Model {
      id,
      renter_id: 1,
      phone: "98765 43210".into(),
      label: None,
      is_primary,
      created_by: "u".into(),
      created_at: now(),
      updated_at: now(),
    };
    let choice = |phones: &[renter_phones::Model]| primary_choice(phones).map(|p| p.id);
    assert_eq!(choice(&[]), None);
    assert_eq!(choice(&[phone(3, false), phone(2, false)]), Some(2));
    assert_eq!(choice(&[phone(2, false), phone(3, true)]), Some(3));
  }
}

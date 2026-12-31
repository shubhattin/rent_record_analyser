//! Rooms, renters, documents and stays: queries, validation and writes. No
//! markup; access checks happen in the callers (shards, procedures and the
//! upload routes). Every write records who did it in `room_activity`.
//!
//! Stays (`tenancies`) give the occupancy: a room is occupied when it has a
//! stay with no end date. `start_date = None` means "since before records".

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, NaiveDate};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DatabaseTransaction,
  EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set, TransactionTrait,
  sea_query::Expr,
};

use crate::entities::renter_documents::{self, DocumentType};
use crate::entities::{renter_files, renters, room_activity, rooms, tenancies};
use crate::features::records::{date_label, inr, today};
use crate::utils::db::{by_id, db_error, now};

/// Longest name, label, phone or note accepted.
const NAME_MAX: usize = 100;
const LABEL_MAX: usize = 60;
const NOTES_MAX: usize = 1000;
/// Largest rent or deposit (₹).
pub const MONEY_MAX: i32 = 10_000_000;
pub const OCCUPANTS_MAX: i16 = 50;

const NO_RENTER: &str = "This renter no longer exists";
const NO_DOCUMENT: &str = "This document no longer exists";

/// `5 Mar 2026 – now`, `before records – 2 Jan 2026`.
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
fn optional_text(raw: &str, max: usize, what: &str) -> Result<Option<String>, String> {
  let text = raw.trim();
  if text.chars().count() > max {
    return Err(format!("{what} is too long (at most {max} characters)"));
  }
  Ok((!text.is_empty()).then(|| text.to_owned()))
}

/// `YYYY-MM-DD` or empty.
pub fn optional_date(raw: &str, what: &str) -> Result<Option<NaiveDate>, String> {
  let raw = raw.trim();
  if raw.is_empty() {
    return Ok(None);
  }
  let date =
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| format!("Enter a valid {what}"))?;
  if !(1900..=2100).contains(&date.year()) {
    return Err(format!("Enter a valid {what}"));
  }
  Ok(Some(date))
}

fn required_date(raw: &str, what: &str) -> Result<NaiveDate, String> {
  optional_date(raw, what)?.ok_or_else(|| format!("Enter the {what}"))
}

/// Whole rupees or empty.
fn optional_money(raw: &str, what: &str) -> Result<Option<i32>, String> {
  let raw = raw.trim().trim_start_matches('₹').replace(',', "");
  if raw.is_empty() {
    return Ok(None);
  }
  let value: i32 = raw
    .parse()
    .map_err(|_| format!("{what} must be a whole number of rupees"))?;
  if !(0..=MONEY_MAX).contains(&value) {
    return Err(format!(
      "{what} must be between ₹0 and {}",
      inr(MONEY_MAX.into())
    ));
  }
  Ok(Some(value))
}

fn optional_occupants(raw: &str) -> Result<Option<i16>, String> {
  let raw = raw.trim();
  if raw.is_empty() {
    return Ok(None);
  }
  let value: i16 = raw
    .parse()
    .map_err(|_| "Occupants must be a whole number".to_owned())?;
  if !(1..=OCCUPANTS_MAX).contains(&value) {
    return Err(format!("Occupants must be between 1 and {OCCUPANTS_MAX}"));
  }
  Ok(Some(value))
}

/// Digits with optional `+`, spaces, dashes or brackets; 6 to 15 digits.
pub fn optional_phone(raw: &str) -> Result<Option<String>, String> {
  let raw = raw.trim();
  if raw.is_empty() {
    return Ok(None);
  }
  let allowed = raw
    .chars()
    .all(|c| c.is_ascii_digit() || matches!(c, '+' | ' ' | '-' | '(' | ')'));
  let digits = raw.chars().filter(char::is_ascii_digit).count();
  if !allowed || !(6..=15).contains(&digits) {
    return Err("Enter a valid phone number".to_owned());
  }
  Ok(Some(raw.split_whitespace().collect::<Vec<_>>().join(" ")))
}

fn required_name(raw: &str) -> Result<String, String> {
  optional_text(raw, NAME_MAX, "Name")?.ok_or_else(|| "Enter the renter's name".to_owned())
}

/// A room code: 2 or 3 digits.
pub fn valid_code(raw: &str) -> Option<String> {
  let code = raw.trim();
  ((2..=3).contains(&code.len()) && code.chars().all(|c| c.is_ascii_digit()))
    .then(|| code.to_owned())
}

// ---------------------------------------------------------------------------
// Activity log
// ---------------------------------------------------------------------------

/// A change in progress: its transaction and who makes it. Dropping it without
/// [`Write::finish`] rolls back.
struct Write<'a> {
  txn: DatabaseTransaction,
  user_id: &'a str,
}

impl<'a> Write<'a> {
  async fn begin(db: &DatabaseConnection, user_id: &'a str) -> Result<Self, String> {
    let txn = db.begin().await.map_err(db_error("begin"))?;
    Ok(Self { txn, user_id })
  }

  /// Record who did what, for the Activity view and per room / renter.
  async fn log(
    &self,
    action: &str,
    summary: &str,
    room_code: Option<&str>,
    renter_id: Option<i32>,
  ) -> Result<(), String> {
    room_activity::ActiveModel {
      user_id: Set(self.user_id.to_owned()),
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

  /// Log the change and commit. Returns the summary, for the toast.
  async fn finish(
    self,
    action: &str,
    summary: String,
    room_code: Option<&str>,
    renter_id: Option<i32>,
  ) -> Result<String, String> {
    self.log(action, &summary, room_code, renter_id).await?;
    self.txn.commit().await.map_err(db_error("commit"))?;
    Ok(summary)
  }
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
) -> Result<Vec<room_activity::Model>, String> {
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

/// A stay with the renter's name.
#[derive(Clone, Debug)]
pub struct Stay {
  pub stay: tenancies::Model,
  pub renter_name: String,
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

  pub fn label(self) -> &'static str {
    match self {
      Self::Occupied => "Occupied",
      Self::Vacant => "Vacant",
      Self::NotRentable => "Not for rent",
    }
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

  /// Sum of the current stays' rent, if any has one.
  pub fn rent(&self) -> Option<i64> {
    let rents: Vec<i64> = self
      .current
      .iter()
      .filter_map(|s| s.stay.monthly_rent.map(i64::from))
      .collect();
    (!rents.is_empty()).then(|| rents.iter().sum())
  }
}

async fn renter_names(
  db: &impl ConnectionTrait,
  ids: impl IntoIterator<Item = i32>,
) -> Result<HashMap<i32, String>, String> {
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

async fn with_names(
  db: &impl ConnectionTrait,
  stays: Vec<tenancies::Model>,
) -> Result<Vec<Stay>, String> {
  let names = renter_names(db, stays.iter().map(|s| s.renter_id)).await?;
  Ok(
    stays
      .into_iter()
      .map(|stay| Stay {
        renter_name: names
          .get(&stay.renter_id)
          .cloned()
          .unwrap_or_else(|| "Unknown".to_owned()),
        stay,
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
pub async fn rooms_overview(db: &DatabaseConnection) -> Result<Vec<RoomInfo>, String> {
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
  for stay in with_names(db, open).await? {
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
) -> Result<Option<(RoomInfo, Vec<Stay>)>, String> {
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
  let stays = with_names(db, stays).await?;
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
  pub photo: Option<i32>,
  pub documents: usize,
}

/// Every renter, current ones first, then by name.
pub async fn renters_list(db: &DatabaseConnection) -> Result<Vec<RenterRow>, String> {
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
  pub photo: Option<renter_files::Model>,
  pub documents: Vec<DocumentInfo>,
  /// Open stays first.
  pub stays: Vec<tenancies::Model>,
}

pub async fn renter_detail(
  db: &DatabaseConnection,
  id: i32,
) -> Result<Option<RenterDetail>, String> {
  let Some(renter) = renters::Entity::find_by_id(id)
    .one(db)
    .await
    .map_err(db_error("load renter"))?
  else {
    return Ok(None);
  };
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
    photo,
    documents,
    stays,
  }))
}

pub async fn file(db: &DatabaseConnection, id: i32) -> Result<Option<renter_files::Model>, String> {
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
}

pub async fn update_room(
  db: &DatabaseConnection,
  user_id: &str,
  code: &str,
  input: &RoomInput,
) -> Result<String, String> {
  let usage = optional_text(&input.usage, LABEL_MAX, "Use")?;
  let notes = optional_text(&input.notes, NOTES_MAX, "Notes")?;
  let w = Write::begin(db, user_id).await?;
  let room = by_id::<rooms::Entity>(&w.txn, code.to_owned(), "This room no longer exists").await?;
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
  if changes.is_empty() {
    return Ok("Nothing changed.".to_owned());
  }
  let mut active: rooms::ActiveModel = room.into();
  active.rentable = Set(input.rentable);
  active.usage = Set(usage);
  active.notes = Set(notes);
  active.updated_by = Set(Some(user_id.to_owned()));
  active.updated_at = Set(now());
  active
    .update(&w.txn)
    .await
    .map_err(db_error("update room"))?;
  let summary = format!("Room {code}: {}", changes.join(", "));
  w.finish("room_update", summary, Some(code), None).await
}

/// The room to move into: it must exist and be for rent.
async fn rentable_room(db: &impl ConnectionTrait, code: &str, hint: &str) -> Result<(), String> {
  let missing = format!("Room {code} doesn't exist");
  if !by_id::<rooms::Entity>(db, code, &missing).await?.rentable {
    return Err(format!("Room {code} is marked not for rent{hint}"));
  }
  Ok(())
}

// ---------------------------------------------------------------------------
// Stays
// ---------------------------------------------------------------------------

/// The optional terms of a stay, as typed.
pub struct TermsInput {
  pub monthly_rent: String,
  pub deposit: String,
  pub occupants: String,
  pub notes: String,
}

struct Terms {
  monthly_rent: Option<i32>,
  deposit: Option<i32>,
  occupants: Option<i16>,
  notes: Option<String>,
}

impl TermsInput {
  fn validate(&self) -> Result<Terms, String> {
    Ok(Terms {
      monthly_rent: optional_money(&self.monthly_rent, "Monthly rent")?,
      deposit: optional_money(&self.deposit, "Deposit")?,
      occupants: optional_occupants(&self.occupants)?,
      notes: optional_text(&self.notes, NOTES_MAX, "Notes")?,
    })
  }
}

/// Assign a renter (existing, or new when `renter_id` is 0) to a room.
pub struct AssignInput {
  pub room_code: String,
  pub renter_id: i32,
  pub new_name: String,
  pub new_phone: String,
  /// Empty = since before records.
  pub start: String,
  pub terms: TermsInput,
}

pub async fn assign(
  db: &DatabaseConnection,
  user_id: &str,
  input: &AssignInput,
) -> Result<String, String> {
  let code = valid_code(&input.room_code).ok_or_else(|| "Pick a room".to_owned())?;
  let start = optional_date(&input.start, "start date")?;
  let terms = input.terms.validate()?;
  let w = Write::begin(db, user_id).await?;
  let hint = ". Change that in the room's settings first.";
  rentable_room(&w.txn, &code, hint).await?;
  let (renter_id, name, created) = if input.renter_id > 0 {
    let renter = by_id::<renters::Entity>(&w.txn, input.renter_id, NO_RENTER).await?;
    (renter.id, renter.name, false)
  } else {
    let name = required_name(&input.new_name)?;
    let phone = optional_phone(&input.new_phone)?;
    let renter = renters::ActiveModel {
      name: Set(name.clone()),
      phone: Set(phone),
      created_by: Set(user_id.to_owned()),
      created_at: Set(now()),
      updated_at: Set(now()),
      ..Default::default()
    }
    .insert(&w.txn)
    .await
    .map_err(db_error("insert renter"))?;
    w.log(
      "renter_create",
      &format!("Added renter {name}"),
      None,
      Some(renter.id),
    )
    .await?;
    (renter.id, name, true)
  };
  if lives_in(&w.txn, &code, renter_id, 0).await? {
    return Err(format!("{name} already lives in room {code}"));
  }
  tenancies::ActiveModel {
    room_code: Set(code.clone()),
    renter_id: Set(renter_id),
    start_date: Set(start),
    end_date: Set(None),
    monthly_rent: Set(terms.monthly_rent),
    deposit: Set(terms.deposit),
    occupants: Set(terms.occupants),
    notes: Set(terms.notes),
    created_by: Set(user_id.to_owned()),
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
  let summary = w
    .finish("assign", summary, Some(&code), Some(renter_id))
    .await?;
  Ok(if created {
    format!("{summary}. New renter added.")
  } else {
    summary
  })
}

async fn find_stay(db: &impl ConnectionTrait, id: i32) -> Result<tenancies::Model, String> {
  by_id::<tenancies::Entity>(db, id, "This stay no longer exists").await
}

/// Whether the renter has an ongoing stay in the room, other than stay `except`.
async fn lives_in(
  db: &impl ConnectionTrait,
  code: &str,
  renter_id: i32,
  except: i32,
) -> Result<bool, String> {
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

async fn renter_name(db: &impl ConnectionTrait, id: i32) -> Result<String, String> {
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
  pub terms: TermsInput,
}

pub async fn update_stay(
  db: &DatabaseConnection,
  user_id: &str,
  id: i32,
  input: &StayInput,
) -> Result<String, String> {
  let start = optional_date(&input.start, "start date")?;
  let end = optional_date(&input.end, "end date")?;
  if let (Some(s), Some(e)) = (start, end)
    && e < s
  {
    return Err("The end date is before the start date".to_owned());
  }
  let terms = input.terms.validate()?;
  let w = Write::begin(db, user_id).await?;
  let stay = find_stay(&w.txn, id).await?;
  if end.is_none()
    && stay.end_date.is_some()
    && lives_in(&w.txn, &stay.room_code, stay.renter_id, id).await?
  {
    return Err("They already have an ongoing stay in this room".to_owned());
  }
  let name = renter_name(&w.txn, stay.renter_id).await?;
  let (code, renter_id) = (stay.room_code.clone(), stay.renter_id);
  let mut active: tenancies::ActiveModel = stay.into();
  active.start_date = Set(start);
  active.end_date = Set(end);
  active.monthly_rent = Set(terms.monthly_rent);
  active.deposit = Set(terms.deposit);
  active.occupants = Set(terms.occupants);
  active.notes = Set(terms.notes);
  active.updated_by = Set(Some(user_id.to_owned()));
  active.updated_at = Set(now());
  active
    .update(&w.txn)
    .await
    .map_err(db_error("update stay"))?;
  let summary = format!(
    "Edited {name}'s stay in room {code} ({})",
    period_label(start, end)
  );
  w.finish("stay_update", summary, Some(&code), Some(renter_id))
    .await
}

/// End an ongoing stay on `end` (the move-out day).
pub async fn end_stay(
  db: &DatabaseConnection,
  user_id: &str,
  id: i32,
  end: &str,
) -> Result<String, String> {
  let end = required_date(end, "move-out date")?;
  let w = Write::begin(db, user_id).await?;
  let stay = find_stay(&w.txn, id).await?;
  if stay.end_date.is_some() {
    return Err("This stay has already ended".to_owned());
  }
  if stay.start_date.is_some_and(|s| end < s) {
    return Err("The move-out date is before they moved in".to_owned());
  }
  let name = renter_name(&w.txn, stay.renter_id).await?;
  let (code, renter_id) = (stay.room_code.clone(), stay.renter_id);
  let mut active: tenancies::ActiveModel = stay.into();
  active.end_date = Set(Some(end));
  active.updated_by = Set(Some(user_id.to_owned()));
  active.updated_at = Set(now());
  active.update(&w.txn).await.map_err(db_error("end stay"))?;
  let summary = format!("{name} moved out of room {code} on {}", date_label(end));
  w.finish("stay_end", summary, Some(&code), Some(renter_id))
    .await
}

/// Move a renter to another room on `date`: the stay ends that day and a new
/// one starts with the same terms.
pub async fn transfer(
  db: &DatabaseConnection,
  user_id: &str,
  id: i32,
  to_code: &str,
  date: &str,
) -> Result<String, String> {
  let to_code = valid_code(to_code).ok_or_else(|| "Pick the room they move to".to_owned())?;
  let date = required_date(date, "moving date")?;
  let w = Write::begin(db, user_id).await?;
  let stay = find_stay(&w.txn, id).await?;
  if stay.end_date.is_some() {
    return Err("This stay has already ended".to_owned());
  }
  if stay.room_code == to_code {
    return Err("Pick a different room".to_owned());
  }
  if stay.start_date.is_some_and(|s| date < s) {
    return Err("The moving date is before they moved in".to_owned());
  }
  rentable_room(&w.txn, &to_code, "").await?;
  let name = renter_name(&w.txn, stay.renter_id).await?;
  if lives_in(&w.txn, &to_code, stay.renter_id, 0).await? {
    return Err(format!("{name} already lives in room {to_code}"));
  }
  let from_code = stay.room_code.clone();
  let renter_id = stay.renter_id;
  let next = tenancies::ActiveModel {
    room_code: Set(to_code.clone()),
    renter_id: Set(renter_id),
    start_date: Set(Some(date)),
    end_date: Set(None),
    monthly_rent: Set(stay.monthly_rent),
    deposit: Set(stay.deposit),
    occupants: Set(stay.occupants),
    notes: Set(Some(format!("Moved from room {from_code}"))),
    created_by: Set(user_id.to_owned()),
    created_at: Set(now()),
    updated_by: Set(None),
    updated_at: Set(now()),
    ..Default::default()
  };
  let mut active: tenancies::ActiveModel = stay.into();
  active.end_date = Set(Some(date));
  active.updated_by = Set(Some(user_id.to_owned()));
  active.updated_at = Set(now());
  active.update(&w.txn).await.map_err(db_error("end stay"))?;
  next.insert(&w.txn).await.map_err(db_error("insert stay"))?;
  let summary = format!(
    "{name} moved from room {from_code} to room {to_code} on {}",
    date_label(date)
  );
  w.log("transfer", &summary, Some(&from_code), Some(renter_id))
    .await?;
  w.finish("transfer", summary, Some(&to_code), None).await
}

/// Delete a stay entered by mistake.
pub async fn delete_stay(
  db: &DatabaseConnection,
  user_id: &str,
  id: i32,
) -> Result<String, String> {
  let w = Write::begin(db, user_id).await?;
  let stay = find_stay(&w.txn, id).await?;
  let name = renter_name(&w.txn, stay.renter_id).await?;
  tenancies::Entity::delete_by_id(id)
    .exec(&w.txn)
    .await
    .map_err(db_error("delete stay"))?;
  let summary = format!(
    "Deleted {name}'s stay in room {} ({})",
    stay.room_code,
    period_label(stay.start_date, stay.end_date)
  );
  w.finish(
    "stay_delete",
    summary,
    Some(&stay.room_code),
    Some(stay.renter_id),
  )
  .await
}

// ---------------------------------------------------------------------------
// Renters
// ---------------------------------------------------------------------------

/// Renter fields as typed; only the name is required.
pub struct RenterInput {
  pub name: String,
  pub phone: String,
  pub dob: String,
  pub age: String,
  pub notes: String,
}

struct ValidRenter {
  name: String,
  phone: Option<String>,
  dob: Option<NaiveDate>,
  age: Option<i16>,
  notes: Option<String>,
}

impl RenterInput {
  fn validate(&self) -> Result<ValidRenter, String> {
    let dob = optional_date(&self.dob, "date of birth")?;
    if dob.is_some_and(|d| d > today()) {
      return Err("The date of birth is in the future".to_owned());
    }
    let age = self.age.trim();
    let age = if age.is_empty() {
      None
    } else {
      let value: i16 = age
        .parse()
        .map_err(|_| "Age must be a whole number".to_owned())?;
      if !(0..=130).contains(&value) {
        return Err("Age must be between 0 and 130".to_owned());
      }
      Some(value)
    };
    Ok(ValidRenter {
      name: required_name(&self.name)?,
      phone: optional_phone(&self.phone)?,
      dob,
      // The date of birth gives the age; a typed age is only kept without it.
      age: if dob.is_some() { None } else { age },
      notes: optional_text(&self.notes, NOTES_MAX, "Notes")?,
    })
  }
}

/// Add a renter with no room. Returns the new id and a toast description.
pub async fn create_renter(
  db: &DatabaseConnection,
  user_id: &str,
  input: &RenterInput,
) -> Result<(i32, String), String> {
  let valid = input.validate()?;
  let w = Write::begin(db, user_id).await?;
  let renter = renters::ActiveModel {
    name: Set(valid.name.clone()),
    phone: Set(valid.phone),
    dob: Set(valid.dob),
    age: Set(valid.age),
    age_on: Set(valid.age.map(|_| today())),
    notes: Set(valid.notes),
    created_by: Set(user_id.to_owned()),
    created_at: Set(now()),
    updated_at: Set(now()),
    ..Default::default()
  }
  .insert(&w.txn)
  .await
  .map_err(db_error("insert renter"))?;
  let summary = format!("Added renter {}", valid.name);
  let summary = w
    .finish("renter_create", summary, None, Some(renter.id))
    .await?;
  Ok((renter.id, summary))
}

pub async fn update_renter(
  db: &DatabaseConnection,
  user_id: &str,
  id: i32,
  input: &RenterInput,
) -> Result<String, String> {
  let valid = input.validate()?;
  let w = Write::begin(db, user_id).await?;
  let renter = by_id::<renters::Entity>(&w.txn, id, NO_RENTER).await?;
  let mut changes = Vec::new();
  if renter.name != valid.name {
    changes.push(format!("name (was {})", renter.name));
  }
  if renter.phone != valid.phone {
    changes.push("phone".to_owned());
  }
  if renter.dob != valid.dob {
    changes.push("date of birth".to_owned());
  }
  if renter.age != valid.age {
    changes.push("age".to_owned());
  }
  if renter.notes != valid.notes {
    changes.push("notes".to_owned());
  }
  if changes.is_empty() {
    return Ok("Nothing changed.".to_owned());
  }
  // Keep when the age was entered unless the age itself changed.
  let age_on = match valid.age {
    None => None,
    Some(age) if renter.age == Some(age) => renter.age_on.or(Some(today())),
    Some(_) => Some(today()),
  };
  let mut active: renters::ActiveModel = renter.into();
  active.name = Set(valid.name.clone());
  active.phone = Set(valid.phone);
  active.dob = Set(valid.dob);
  active.age = Set(valid.age);
  active.age_on = Set(age_on);
  active.notes = Set(valid.notes);
  active.updated_at = Set(now());
  active
    .update(&w.txn)
    .await
    .map_err(db_error("update renter"))?;
  let summary = format!("Updated {}: {}", valid.name, changes.join(", "));
  w.finish("renter_update", summary, None, Some(id)).await
}

/// Storage keys of the files matching `filter`.
async fn file_keys(db: &impl ConnectionTrait, filter: Expr) -> Result<Vec<String>, String> {
  let files = renter_files::Entity::find().filter(filter).all(db).await;
  let files = files.map_err(db_error("load files"))?;
  Ok(files.into_iter().map(|f| f.object_key).collect())
}

/// Delete a renter with their stays, documents and files. Returns the toast
/// description and the storage keys to delete.
pub async fn delete_renter(
  db: &DatabaseConnection,
  user_id: &str,
  id: i32,
) -> Result<(String, Vec<String>), String> {
  let w = Write::begin(db, user_id).await?;
  let renter = by_id::<renters::Entity>(&w.txn, id, NO_RENTER).await?;
  let keys = file_keys(&w.txn, renter_files::Column::RenterId.eq(id)).await?;
  renters::Entity::delete_by_id(id)
    .exec(&w.txn)
    .await
    .map_err(db_error("delete renter"))?;
  let summary = format!(
    "Deleted renter {} with their stays and documents",
    renter.name
  );
  Ok((
    w.finish("renter_delete", summary, None, Some(id)).await?,
    keys,
  ))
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
  user_id: &str,
  renter_id: i32,
  input: &DocumentInput,
) -> Result<String, String> {
  let doc_type = DocumentType::parse(input.doc_type.trim())
    .ok_or_else(|| "Pick the document type".to_owned())?;
  let label = optional_text(&input.label, LABEL_MAX, "Name")?;
  if doc_type == DocumentType::Other && label.is_none() {
    return Err("Name the document (e.g. Driving licence)".to_owned());
  }
  let number = optional_text(&input.number, LABEL_MAX, "Number")?;
  let w = Write::begin(db, user_id).await?;
  let name = by_id::<renters::Entity>(&w.txn, renter_id, NO_RENTER)
    .await?
    .name;
  renter_documents::ActiveModel {
    renter_id: Set(renter_id),
    doc_type: Set(doc_type),
    label: Set(label.clone()),
    number: Set(number),
    created_by: Set(user_id.to_owned()),
    created_at: Set(now()),
    ..Default::default()
  }
  .insert(&w.txn)
  .await
  .map_err(db_error("insert document"))?;
  let title = document_title(doc_type, label.as_deref());
  let summary = format!("Added {title} for {name}");
  w.finish("document_add", summary, None, Some(renter_id))
    .await
}

/// `Aadhaar`, or the label for "other" documents.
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
  user_id: &str,
  id: i32,
) -> Result<(String, Vec<String>), String> {
  let w = Write::begin(db, user_id).await?;
  let doc = by_id::<renter_documents::Entity>(&w.txn, id, NO_DOCUMENT).await?;
  let keys = file_keys(&w.txn, renter_files::Column::DocumentId.eq(id)).await?;
  renter_documents::Entity::delete_by_id(id)
    .exec(&w.txn)
    .await
    .map_err(db_error("delete document"))?;
  let name = renter_name(&w.txn, doc.renter_id).await?;
  let summary = format!(
    "Deleted {} of {name}",
    document_title(doc.doc_type, doc.label.as_deref())
  );
  Ok((
    w.finish("document_delete", summary, None, Some(doc.renter_id))
      .await?,
    keys,
  ))
}

/// Where an upload goes: the renter's photo or a document's files.
pub struct UploadTarget {
  pub renter_id: i32,
  pub document_id: Option<i32>,
}

/// Check that the renter (and document, if any) exist and belong together.
pub async fn check_target(db: &DatabaseConnection, target: &UploadTarget) -> Result<(), String> {
  let renter = renters::Entity::find_by_id(target.renter_id)
    .one(db)
    .await
    .map_err(db_error("load renter"))?;
  if renter.is_none() {
    return Err(NO_RENTER.to_owned());
  }
  if let Some(doc_id) = target.document_id {
    let doc = renter_documents::Entity::find_by_id(doc_id)
      .one(db)
      .await
      .map_err(db_error("load document"))?;
    if doc.is_none_or(|d| d.renter_id != target.renter_id) {
      return Err(NO_DOCUMENT.to_owned());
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
  user_id: &str,
  target: &UploadTarget,
  key: &str,
  content_type: &str,
  size: usize,
) -> Result<(String, Vec<String>), String> {
  let w = Write::begin(db, user_id).await?;
  let name = renter_name(&w.txn, target.renter_id).await?;
  let mut replaced = Vec::new();
  let summary = match target.document_id {
    None => {
      let old = renter_files::Entity::find()
        .filter(renter_files::Column::RenterId.eq(target.renter_id))
        .filter(renter_files::Column::DocumentId.is_null())
        .all(&w.txn)
        .await
        .map_err(db_error("load photo"))?;
      for photo in old {
        renter_files::Entity::delete_by_id(photo.id)
          .exec(&w.txn)
          .await
          .map_err(db_error("delete photo"))?;
        replaced.push(photo.object_key);
      }
      format!("Set {name}'s photo")
    }
    Some(doc_id) => {
      let doc = by_id::<renter_documents::Entity>(&w.txn, doc_id, NO_DOCUMENT).await?;
      let count = renter_files::Entity::find()
        .filter(renter_files::Column::DocumentId.eq(doc_id))
        .count(&w.txn)
        .await
        .map_err(db_error("count files"))?;
      if count >= FILES_PER_DOCUMENT {
        return Err(format!(
          "A document can have at most {FILES_PER_DOCUMENT} files"
        ));
      }
      format!(
        "Added a file to {name}'s {}",
        document_title(doc.doc_type, doc.label.as_deref())
      )
    }
  };
  renter_files::ActiveModel {
    renter_id: Set(target.renter_id),
    document_id: Set(target.document_id),
    object_key: Set(key.to_owned()),
    content_type: Set(content_type.to_owned()),
    size_bytes: Set(i32::try_from(size).unwrap_or(i32::MAX)),
    created_by: Set(user_id.to_owned()),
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
  Ok((
    w.finish(action, summary, None, Some(target.renter_id))
      .await?,
    replaced,
  ))
}

/// Delete one file (a document page or the photo). Returns the keys to delete.
pub async fn delete_file(
  db: &DatabaseConnection,
  user_id: &str,
  id: i32,
) -> Result<(String, Vec<String>), String> {
  let w = Write::begin(db, user_id).await?;
  let file = by_id::<renter_files::Entity>(&w.txn, id, "This file no longer exists").await?;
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
      notes: None,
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
    assert_eq!(optional_money("₹5,000", "Rent").unwrap(), Some(5000));
    assert!(optional_money("-5", "Rent").is_err());
    assert_eq!(optional_money(" ", "Rent").unwrap(), None);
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
      dob: "1990-01-01".into(),
      age: "40".into(),
      notes: "".into(),
    };
    let valid = input.validate().unwrap();
    assert_eq!(valid.name, "Ravi");
    assert_eq!(valid.age, None);
    assert!(
      RenterInput {
        name: " ".into(),
        phone: "".into(),
        dob: "".into(),
        age: "".into(),
        notes: "".into()
      }
      .validate()
      .is_err()
    );
  }
}

//! Collected rent that a collector kept back (`held`) or handed over later
//! (`settled`): validation, writes and balances. No markup here; access checks
//! happen in the callers (via [`crate::features::auth::require_withholder`]).
//!
//! Nothing here checks *whose* entry it is: for a non-admin the caller must pass
//! their own id as `holder_id` to [`create`], [`list`] and [`summary`], and
//! [`delete`] is for admins only.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use sea_orm::{
  ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
  QueryOrder, QuerySelect, Select, Set, TransactionTrait,
};
use serde_json::{Value, json};

use crate::entities::collector_holds::{self, HoldKind};
use crate::features::audit::{self, Actor, AuditEntry};
use crate::features::lang::Msg;
use crate::features::records::{self, inr, month_label};
use crate::msg;
use crate::utils::db::{by_id, db_error, now};

fn missing() -> Msg {
  msg!(hold_err_missing)
}

/// Longest note on an entry, in characters.
pub const NOTES_MAX: usize = 500;

/// Raw form input.
#[derive(Clone, Debug, Default)]
pub struct HoldInput {
  pub holder_id: String,
  /// `held` or `settled`.
  pub kind: String,
  /// `YYYY-MM-DD`.
  pub date: String,
  /// `YYYY-MM`.
  pub month: String,
  pub amount: String,
  pub notes: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidHold {
  pub holder_id: String,
  pub kind: HoldKind,
  pub date: NaiveDate,
  /// `YYYY-MM`.
  pub month: String,
  pub amount: i32,
  pub notes: Option<String>,
}

impl HoldInput {
  pub fn validate(&self) -> Result<ValidHold, Msg> {
    let holder_id = self.holder_id.trim();
    if holder_id.is_empty() {
      return Err(msg!(hold_err_holder));
    }
    let kind = HoldKind::parse(self.kind.trim()).ok_or_else(|| msg!(hold_err_kind))?;
    let date = NaiveDate::parse_from_str(self.date.trim(), "%Y-%m-%d")
      .ok()
      .filter(|date| (2000..=2100).contains(&date.year()))
      .ok_or_else(|| msg!(hold_err_date))?;
    let (year, month) = records::parse_month(&self.month).ok_or_else(|| msg!(hold_err_month))?;
    let amount: i32 = self
      .amount
      .trim()
      .parse()
      .map_err(|_| msg!(record_err_amount_whole))?;
    if !(1..=records::AMOUNT_MAX).contains(&amount) {
      return Err(msg!(
        record_err_amount_range,
        max: inr(records::AMOUNT_MAX.into()),
      ));
    }
    let notes = self.notes.trim();
    if notes.chars().count() > NOTES_MAX {
      return Err(msg!(record_err_notes, max: NOTES_MAX));
    }
    Ok(ValidHold {
      holder_id: holder_id.to_owned(),
      kind,
      date,
      month: format!("{year:04}-{month:02}"),
      amount,
      notes: (!notes.is_empty()).then(|| notes.to_owned()),
    })
  }
}

/// `Withheld ₹5,000 for December 2026`, for the toast.
fn done(hold: &collector_holds::Model) -> Msg {
  let (year, month) = records::parse_month(&hold.month).unwrap_or((0, 1));
  msg!(
    hold_done,
    kind: hold.kind.slug(),
    amount: inr(hold.amount.into()),
    month,
    year: year.to_string(),
  )
}

/// `Withheld ₹5,000 for December 2026`, in English for the audit log.
fn describe(hold: &collector_holds::Model) -> String {
  format!(
    "{} {} for {}",
    hold.kind.label(),
    inr(hold.amount.into()),
    month_label(&hold.month)
  )
}

/// An entry's fields for the audit log.
fn snapshot(hold: &collector_holds::Model) -> Value {
  json!({
    "holder_id": hold.holder_id,
    "kind": hold.kind.slug(),
    "amount": hold.amount,
    "month": hold.month,
    "date": hold.date.to_string(),
    "notes": hold.notes,
  })
}

/// Add an entry. Returns a short description for the toast.
pub async fn create(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  input: &HoldInput,
  holder_name: Option<&str>,
) -> Result<Msg, Msg> {
  let valid = input.validate()?;
  let txn = db.begin().await.map_err(db_error("begin"))?;
  let created = collector_holds::ActiveModel {
    holder_id: Set(valid.holder_id),
    month: Set(valid.month),
    date: Set(valid.date),
    kind: Set(valid.kind),
    amount: Set(valid.amount),
    notes: Set(valid.notes),
    created_by: Set(actor.user_id.to_owned()),
    created_at: Set(now()),
    ..Default::default()
  }
  .insert(&txn)
  .await
  .map_err(db_error("insert hold"))?;
  let holder = holder_name
    .filter(|s| !s.trim().is_empty())
    .unwrap_or(&created.holder_id);
  let described = describe(&created);
  let mut details = snapshot(&created);
  details["holder_name"] = json!(holder_name);
  audit::record(
    &txn,
    AuditEntry {
      actor,
      action: "hold.create",
      entity_type: "hold",
      entity_id: created.id.to_string(),
      summary: &format!("{described} ({holder})"),
      details,
    },
  )
  .await?;
  txn.commit().await.map_err(db_error("commit"))?;
  Ok(done(&created))
}

/// Delete an entry permanently. Returns a short description for the toast.
pub async fn delete(db: &DatabaseConnection, actor: Actor<'_>, id: i32) -> Result<Msg, Msg> {
  let txn = db.begin().await.map_err(db_error("begin"))?;
  let existing = by_id::<collector_holds::Entity>(&txn, id, missing()).await?;
  let deleted = collector_holds::Entity::delete_by_id(id)
    .exec(&txn)
    .await
    .map_err(db_error("delete hold"))?;
  // Someone else deleted it since it was loaded.
  if deleted.rows_affected == 0 {
    return Err(missing());
  }
  let described = describe(&existing);
  let mut details = snapshot(&existing);
  details["id"] = json!(existing.id);
  details["created_by"] = json!(existing.created_by);
  details["created_at"] = json!(existing.created_at.to_rfc3339());
  audit::record(
    &txn,
    AuditEntry {
      actor,
      action: "hold.delete",
      entity_type: "hold",
      entity_id: id.to_string(),
      summary: &format!("Deleted entry: {described}"),
      details: json!({ "deleted": details }),
    },
  )
  .await?;
  txn.commit().await.map_err(db_error("commit"))?;
  Ok(done(&existing))
}

/// Every entry, or only `holder_id`'s.
fn filtered(holder_id: Option<&str>) -> Select<collector_holds::Entity> {
  let query = collector_holds::Entity::find();
  match holder_id {
    Some(id) => query.filter(collector_holds::Column::HolderId.eq(id)),
    None => query,
  }
}

/// The newest `limit` entries (only `holder_id`'s, if given), and how many there
/// are in total.
pub async fn list(
  db: &DatabaseConnection,
  holder_id: Option<&str>,
  limit: u64,
) -> Result<(Vec<collector_holds::Model>, u64), Msg> {
  let query = filtered(holder_id);
  let total = query
    .clone()
    .count(db)
    .await
    .map_err(db_error("count holds"))?;
  let rows = query
    .order_by_desc(collector_holds::Column::Date)
    .order_by_desc(collector_holds::Column::Id)
    .limit(limit)
    .all(db)
    .await
    .map_err(db_error("load holds"))?;
  Ok((rows, total))
}

/// One collector's totals, in rupees.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HolderBalance {
  pub holder_id: String,
  pub total_held: i64,
  pub total_settled: i64,
  /// Held minus handed over: `> 0` still holding money, `< 0` handed over too much.
  pub current_held: i64,
  /// Unsettled portion of `cycle_month`'s holds after handovers settle the
  /// oldest held months first (FIFO).
  pub cycle_net_held: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HoldsSummary {
  /// Money collectors hold now. Someone who handed over too much counts as 0, so
  /// they don't hide what another collector holds.
  pub current_held: i64,
  /// Unsettled money held from the cycle month's rent (FIFO), counted the same way.
  pub cycle_net_held: i64,
  /// Everyone with an entry, largest `current_held` first.
  pub holders: Vec<HolderBalance>,
}

/// Balances from `rows`; `cycle_month` is `YYYY-MM`.
///
/// Handovers settle a collector's oldest held months first (FIFO) so a handover
/// tagged to the current cycle clears earlier held months before reducing the
/// current cycle's held figure.
pub fn summarize(rows: &[collector_holds::Model], cycle_month: &str) -> HoldsSummary {
  let cycle_month = cycle_month.trim();
  let mut by_holder: BTreeMap<&str, (i64, i64, BTreeMap<&str, i64>)> = BTreeMap::new();
  for row in rows {
    let entry = by_holder.entry(&row.holder_id).or_default();
    let amount = i64::from(row.amount);
    match row.kind {
      HoldKind::Held => {
        entry.0 += amount;
        *entry.2.entry(row.month.trim()).or_default() += amount;
      }
      HoldKind::Settled => {
        entry.1 += amount;
      }
    }
  }
  let mut holders: Vec<HolderBalance> = by_holder
    .into_iter()
    .map(|(holder_id, (total_held, total_settled, held_by_month))| {
      let mut remaining_settled = total_settled;
      let mut cycle_net_held = 0i64;
      for (month, held) in held_by_month {
        let cleared = held.min(remaining_settled);
        remaining_settled -= cleared;
        if month == cycle_month {
          cycle_net_held = held - cleared;
        }
      }
      HolderBalance {
        holder_id: holder_id.to_owned(),
        total_held,
        total_settled,
        current_held: total_held - total_settled,
        cycle_net_held,
      }
    })
    .collect();
  // Stable: ties keep the map's holder id order.
  holders.sort_by_key(|h| Reverse(h.current_held));
  HoldsSummary {
    current_held: holders.iter().map(|h| h.current_held.max(0)).sum(),
    cycle_net_held: holders.iter().map(|h| h.cycle_net_held.max(0)).sum(),
    holders,
  }
}

/// Balances of everyone, or only of `holder_id`.
pub async fn summary(
  db: &DatabaseConnection,
  holder_id: Option<&str>,
  cycle_month: &str,
) -> Result<HoldsSummary, Msg> {
  let rows = filtered(holder_id)
    .all(db)
    .await
    .map_err(db_error("load holds"))?;
  Ok(summarize(&rows, cycle_month))
}

#[cfg(test)]
mod tests {
  use sea_orm::{DbBackend, QueryTrait};

  use super::*;

  fn input() -> HoldInput {
    HoldInput {
      holder_id: " u1 ".into(),
      kind: "held".into(),
      date: "2026-12-05".into(),
      month: "2026-11".into(),
      amount: " 5000 ".into(),
      notes: "  ".into(),
    }
  }

  #[test]
  fn validates_input() {
    assert_eq!(
      input().validate().unwrap(),
      ValidHold {
        holder_id: "u1".into(),
        kind: HoldKind::Held,
        date: NaiveDate::from_ymd_opt(2026, 12, 5).unwrap(),
        month: "2026-11".into(),
        amount: 5000,
        notes: None,
      }
    );
    let settled = HoldInput {
      kind: "settled".into(),
      notes: " UPI ".into(),
      ..input()
    };
    let settled = settled.validate().unwrap();
    assert_eq!(settled.kind, HoldKind::Settled);
    assert_eq!(settled.notes.as_deref(), Some("UPI"));
  }

  #[test]
  fn rejects_missing_holder() {
    for holder_id in ["", "  "] {
      let holder_id = holder_id.into();
      assert!(
        HoldInput {
          holder_id,
          ..input()
        }
        .validate()
        .is_err()
      );
    }
  }

  #[test]
  fn rejects_bad_kind() {
    for kind in ["", "Held", "rent"] {
      let kind = kind.into();
      assert!(HoldInput { kind, ..input() }.validate().is_err());
    }
  }

  #[test]
  fn rejects_bad_date() {
    for date in ["", "2026-02-30", "05-12-2026", "1999-12-31", "2101-01-01"] {
      let result = HoldInput {
        date: date.into(),
        ..input()
      }
      .validate();
      assert!(result.is_err(), "{date:?}");
    }
  }

  #[test]
  fn rejects_bad_month() {
    for month in ["", "2026-13", "2026-1", "1999-12"] {
      let result = HoldInput {
        month: month.into(),
        ..input()
      }
      .validate();
      assert!(result.is_err(), "{month:?}");
    }
  }

  #[test]
  fn limits_amount() {
    let amount = |raw: &str| {
      HoldInput {
        amount: raw.into(),
        ..input()
      }
      .validate()
      .map(|v| v.amount)
    };
    assert_eq!(amount("1"), Ok(1));
    assert_eq!(
      amount(&records::AMOUNT_MAX.to_string()),
      Ok(records::AMOUNT_MAX)
    );
    let above = (records::AMOUNT_MAX + 1).to_string();
    for raw in ["", "0", "-5", "12.5", "abc", "99999999999", &above] {
      assert!(amount(raw).is_err(), "{raw:?}");
    }
  }

  #[test]
  fn limits_notes() {
    let notes = |raw: String| {
      HoldInput {
        notes: raw,
        ..input()
      }
      .validate()
    };
    // Characters, not bytes.
    assert!(notes("₹".repeat(NOTES_MAX)).is_ok());
    assert!(notes("a".repeat(NOTES_MAX + 1)).is_err());
  }

  #[test]
  fn kinds_round_trip() {
    for kind in [HoldKind::Held, HoldKind::Settled] {
      assert_eq!(HoldKind::parse(kind.slug()), Some(kind));
    }
  }

  #[test]
  fn holder_filter_is_strict() {
    let sql = |id| filtered(id).build(DbBackend::Postgres).to_string();
    assert!(!sql(None).contains("WHERE"));
    assert!(sql(Some("u1")).contains(r#""holder_id" = 'u1'"#));
    // An empty id matches nobody rather than everybody.
    assert!(sql(Some("")).contains(r#""holder_id" = ''"#));
  }

  fn hold(holder: &str, kind: HoldKind, month: &str, amount: i32) -> collector_holds::Model {
    collector_holds::Model {
      id: 1,
      holder_id: holder.into(),
      month: month.into(),
      date: NaiveDate::from_ymd_opt(2026, 12, 5).unwrap(),
      kind,
      amount,
      notes: None,
      created_by: holder.into(),
      created_at: now(),
    }
  }

  /// `(total_held, total_settled, current_held, cycle_net_held)`.
  fn totals(h: &HolderBalance) -> (i64, i64, i64, i64) {
    (
      h.total_held,
      h.total_settled,
      h.current_held,
      h.cycle_net_held,
    )
  }

  use HoldKind::{Held, Settled};

  #[test]
  fn no_entries() {
    assert_eq!(summarize(&[], "2026-12"), HoldsSummary::default());
  }

  #[test]
  fn single_hold() {
    let s = summarize(&[hold("a", Held, "2026-12", 5000)], "2026-12");
    assert_eq!((s.current_held, s.cycle_net_held), (5000, 5000));
    assert_eq!(s.holders.len(), 1);
    assert_eq!(s.holders[0].holder_id, "a");
    assert_eq!(totals(&s.holders[0]), (5000, 0, 5000, 5000));
  }

  #[test]
  fn partial_then_full_settlement() {
    let mut rows = vec![
      hold("a", Held, "2026-12", 5000),
      hold("a", Settled, "2026-12", 2000),
    ];
    let s = summarize(&rows, "2026-12");
    assert_eq!((s.current_held, s.cycle_net_held), (3000, 3000));
    assert_eq!(totals(&s.holders[0]), (5000, 2000, 3000, 3000));

    rows.push(hold("a", Settled, "2026-12", 3000));
    let s = summarize(&rows, "2026-12");
    assert_eq!((s.current_held, s.cycle_net_held), (0, 0));
    // Settled collectors stay listed.
    assert_eq!(totals(&s.holders[0]), (5000, 5000, 0, 0));
  }

  #[test]
  fn collectors_sort_by_held_then_id() {
    let s = summarize(
      &[
        hold("c", Held, "2026-12", 1000),
        hold("b", Held, "2026-12", 4000),
        hold("a", Held, "2026-12", 1000),
      ],
      "2026-12",
    );
    let ids: Vec<_> = s.holders.iter().map(|h| h.holder_id.as_str()).collect();
    assert_eq!(ids, ["b", "a", "c"]);
    assert_eq!(s.current_held, 6000);
  }

  #[test]
  fn cycle_counts_only_its_month() {
    let rows = [
      hold("a", Held, "2026-11", 4000),
      hold("a", Held, "2026-12", 1500),
      hold("a", Settled, "2026-11", 1000),
    ];
    let cycle = |month| {
      let s = summarize(&rows, month);
      assert_eq!(s.current_held, 4500);
      s.cycle_net_held
    };
    assert_eq!(cycle("2026-11"), 3000);
    assert_eq!(cycle("2026-12"), 1500);
    assert_eq!(cycle("2026-10"), 0);
  }

  #[test]
  fn handover_settles_oldest_held_month_first() {
    // Collector held ₹3,000 in Nov and ₹2,000 in Dec, then handed over ₹3,000
    // tagged to Dec: FIFO clears Nov first so Dec still has ₹2,000 held.
    let rows = [
      hold("a", Held, "2026-11", 3000),
      hold("a", Held, "2026-12", 2000),
      hold("a", Settled, "2026-12", 3000),
    ];
    let dec = summarize(&rows, "2026-12");
    assert_eq!((dec.current_held, dec.cycle_net_held), (2000, 2000));
    let nov = summarize(&rows, "2026-11");
    assert_eq!((nov.current_held, nov.cycle_net_held), (2000, 0));
  }

  #[test]
  fn over_settling_does_not_hide_others() {
    let s = summarize(
      &[
        hold("a", Held, "2026-12", 1000),
        hold("a", Settled, "2026-12", 3000),
        hold("b", Held, "2026-12", 5000),
      ],
      "2026-12",
    );
    assert_eq!((s.current_held, s.cycle_net_held), (5000, 5000));
    assert_eq!(s.holders[0].holder_id, "b");
    assert_eq!(totals(&s.holders[1]), (1000, 3000, -2000, 0));
  }
}

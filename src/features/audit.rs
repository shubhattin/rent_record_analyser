//! Admin-only audit log (`audit_logs`): who changed what, with structured
//! details. No markup; writers call [`record`] with their open transaction, so
//! an entry is only kept when the change itself is.

use sea_orm::{
  ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, PaginatorTrait,
  QueryFilter, QueryOrder, QuerySelect, Select, Set,
};

use crate::entities::audit_logs;
use crate::features::auth::{Access, Viewer};
use crate::utils::db::{db_error, now};

/// Entity types as (slug, label), for the filter; `all` means no filter.
pub const ENTITY_TYPES: [(&str, &str); 12] = [
  ("all", "All"),
  ("record", "Records"),
  ("renter", "Renters"),
  ("phone", "Phones"),
  ("stay", "Stays"),
  ("room", "Rooms"),
  ("rate_change", "Rent changes"),
  ("adjustment", "Adjustments"),
  ("document", "Documents"),
  ("file", "Files"),
  ("permission", "Permissions"),
  ("hold", "Withheld funds"),
];

/// Who made a change: auth-server user id and their role here at the time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actor<'a> {
  pub user_id: &'a str,
  pub role: &'a str,
}

impl<'a> Actor<'a> {
  pub fn from_viewer(viewer: &'a Viewer) -> Self {
    Self {
      user_id: &viewer.user.id,
      role: match viewer.access {
        Access::Admin => "admin",
        Access::Adder => "adder",
        Access::Viewer => "viewer",
      },
    }
  }

  pub fn admin(user_id: &'a str) -> Self {
    Self::new(user_id, true)
  }

  /// Only admins and adders can write, so a non-admin is an adder.
  pub fn new(user_id: &'a str, is_admin: bool) -> Self {
    Self {
      user_id,
      role: if is_admin { "admin" } else { "adder" },
    }
  }
}

/// One change to log.
#[derive(Clone, Debug)]
pub struct AuditEntry<'a> {
  pub actor: Actor<'a>,
  pub action: &'a str,
  /// A slug from [`ENTITY_TYPES`].
  pub entity_type: &'a str,
  pub entity_id: String,
  pub summary: &'a str,
  pub details: serde_json::Value,
}

/// Adds `entry` on the caller's connection or transaction.
pub async fn record(db: &impl ConnectionTrait, entry: AuditEntry<'_>) -> Result<(), String> {
  audit_logs::ActiveModel {
    actor_id: Set(entry.actor.user_id.to_owned()),
    actor_role: Set(entry.actor.role.to_owned()),
    action: Set(entry.action.to_owned()),
    entity_type: Set(entry.entity_type.to_owned()),
    entity_id: Set(entry.entity_id),
    summary: Set(entry.summary.to_owned()),
    details: Set(entry.details),
    created_at: Set(now()),
    ..Default::default()
  }
  .insert(db)
  .await
  .map_err(db_error("write audit log"))?;
  Ok(())
}

/// Which entries to list. `None`, an empty string and `all` don't filter.
#[derive(Clone, Debug, Default)]
pub struct AuditFilter {
  pub entity_type: Option<String>,
  pub action: Option<String>,
  pub actor_id: Option<String>,
}

fn active(value: &Option<String>) -> Option<&str> {
  value
    .as_deref()
    .map(str::trim)
    .filter(|v| !v.is_empty() && *v != "all")
}

fn filtered(filter: &AuditFilter) -> Select<audit_logs::Entity> {
  let columns = [
    (audit_logs::Column::EntityType, &filter.entity_type),
    (audit_logs::Column::Action, &filter.action),
    (audit_logs::Column::ActorId, &filter.actor_id),
  ];
  let mut query = audit_logs::Entity::find();
  for (column, value) in columns {
    if let Some(value) = active(value) {
      query = query.filter(column.eq(value));
    }
  }
  query
}

/// The newest `limit` matching entries, and how many match in total.
pub async fn list(
  db: &DatabaseConnection,
  filter: &AuditFilter,
  limit: u64,
) -> Result<(Vec<audit_logs::Model>, u64), String> {
  let query = filtered(filter);
  let total = query
    .clone()
    .count(db)
    .await
    .map_err(db_error("count audit log"))?;
  let rows = query
    .order_by_desc(audit_logs::Column::CreatedAt)
    .order_by_desc(audit_logs::Column::Id)
    .limit(limit)
    .all(db)
    .await
    .map_err(db_error("load audit log"))?;
  Ok((rows, total))
}

/// `details` as indented JSON.
pub fn pretty_details(details: &serde_json::Value) -> String {
  serde_json::to_string_pretty(details).unwrap_or_else(|_| details.to_string())
}

#[cfg(test)]
mod tests {
  use sea_orm::{DbBackend, QueryTrait};
  use serde_json::json;

  use super::*;
  use crate::features::auth::User;

  fn sql(filter: &AuditFilter) -> String {
    filtered(filter).build(DbBackend::Postgres).to_string()
  }

  #[test]
  fn actor_roles() {
    assert_eq!(Actor::admin("u1"), Actor::new("u1", true));
    assert_eq!(Actor::admin("u1").role, "admin");
    assert_eq!(Actor::new("u2", false).role, "adder");
    for (access, role) in [
      (Access::Admin, "admin"),
      (Access::Adder, "adder"),
      (Access::Viewer, "viewer"),
    ] {
      let viewer = Viewer {
        user: User {
          id: "u3".to_owned(),
          name: "A".to_owned(),
          email: "a@b.c".to_owned(),
          email_verified: true,
          role: String::new(),
          banned: None,
        },
        access,
        can_withhold: false,
      };
      let actor = Actor::from_viewer(&viewer);
      assert_eq!((actor.user_id, actor.role), ("u3", role));
    }
  }

  #[test]
  fn entity_types_are_unique() {
    let mut slugs: Vec<_> = ENTITY_TYPES.iter().map(|(slug, _)| slug).collect();
    slugs.sort_unstable();
    slugs.dedup();
    assert_eq!(slugs.len(), ENTITY_TYPES.len());
    assert_eq!(ENTITY_TYPES[0].0, "all");
  }

  #[test]
  fn blank_and_all_do_not_filter() {
    assert!(!sql(&AuditFilter::default()).contains("WHERE"));
    let filter = AuditFilter {
      entity_type: Some("all".to_owned()),
      action: Some(" ".to_owned()),
      actor_id: None,
    };
    assert!(!sql(&filter).contains("WHERE"));
  }

  #[test]
  fn filters_combine() {
    let query = sql(&AuditFilter {
      entity_type: Some("stay".to_owned()),
      action: Some("update".to_owned()),
      actor_id: Some("u1".to_owned()),
    });
    assert!(query.contains(r#""entity_type" = 'stay'"#), "{query}");
    assert!(query.contains(r#""action" = 'update'"#), "{query}");
    assert!(query.contains(r#""actor_id" = 'u1'"#), "{query}");
    assert_eq!(query.matches(" AND ").count(), 2, "{query}");
  }

  #[test]
  fn details_are_indented() {
    assert_eq!(pretty_details(&json!({})), "{}");
    assert_eq!(
      pretty_details(&json!({ "after": { "rent": 4000 } })),
      "{\n  \"after\": {\n    \"rent\": 4000\n  }\n}"
    );
  }
}

//! Access rows for non-admin users (`user_permissions`), managed by admins from the
//! Users tab.
//!
//! `role` is plain text: `adder`, `viewer`, or `none` (access revoked, row kept so the
//! user stays listed and can be granted access again). [`super::auth::Access::parse`]
//! treats anything else as no access.
//!
//! `can_withhold` lets an adder record rent they kept back ([`super::holds`]); it is
//! cleared when they stop being an adder.
//!
//! Every write is logged to the audit log in the same transaction.

use sea_orm::{
  ActiveModelTrait, DatabaseConnection, EntityTrait, QueryOrder, QuerySelect, Set, TransactionTrait,
};
use serde_json::json;

use crate::entities::user_permissions;
use crate::features::audit::{self, Actor, AuditEntry};
use crate::features::lang::Msg;
use crate::msg;
use crate::utils::db::{by_id, db_error, now};

fn missing() -> Msg {
  msg!(perm_err_missing)
}

/// Roles a newly added user can get.
pub const GRANTABLE: [&str; 2] = ["adder", "viewer"];

/// The roles an admin can set.
pub const ROLES: [&str; 3] = ["adder", "viewer", "none"];

/// The `access_role` variant for a role value (`none` and unknown values read as
/// no access).
pub fn role_slug(role: &str) -> &'static str {
  match role {
    "adder" => "adder",
    "viewer" => "viewer",
    _ => "none",
  }
}

/// English label for a role value, for the audit log (`none` and unknown values
/// read as no access). Pages show `access_role` instead.
pub fn role_label(role: &str) -> &'static str {
  match role {
    "adder" => "Adder",
    "viewer" => "Viewer",
    _ => "No access",
  }
}

/// Every managed user, oldest first.
pub async fn list(db: &DatabaseConnection) -> Result<Vec<user_permissions::Model>, Msg> {
  user_permissions::Entity::find()
    .order_by_asc(user_permissions::Column::CreatedAt)
    .order_by_asc(user_permissions::Column::UserId)
    .all(db)
    .await
    .map_err(db_error("load permissions"))
}

/// Set an existing row's role. Only users already listed can be changed. Returns a
/// short description for the toast. Setting the same role again changes (and logs) nothing.
pub async fn set_role(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  user_id: &str,
  target_name: Option<&str>,
  role: &str,
) -> Result<Msg, Msg> {
  if !ROLES.contains(&role) {
    return Err(msg!(perm_err_unknown_role));
  }
  let label = target_name
    .filter(|s| !s.trim().is_empty())
    .unwrap_or(user_id);
  let txn = db.begin().await.map_err(db_error("begin"))?;
  let existing = user_permissions::Entity::find_by_id(user_id.to_owned())
    .lock_exclusive()
    .one(&txn)
    .await
    .map_err(db_error("load by id"))?
    .ok_or_else(missing)?;
  if existing.role != role {
    let old_role = existing.role.clone();
    let mut before = json!({ "role": old_role });
    let mut after = json!({ "role": role });
    if role != "adder" && existing.can_withhold {
      before["can_withhold"] = json!(true);
      after["can_withhold"] = json!(false);
    }
    let mut active: user_permissions::ActiveModel = existing.into();
    active.role = Set(role.to_owned());
    if role != "adder" {
      active.can_withhold = Set(false);
    }
    active
      .update(&txn)
      .await
      .map_err(db_error("change permission"))?;
    audit::record(
      &txn,
      AuditEntry {
        actor,
        action: "permission.update",
        entity_type: "permission",
        entity_id: user_id.to_owned(),
        summary: &format!(
          "Changed access for {label} from {} to {}",
          role_label(&old_role),
          role_label(role)
        ),
        details: json!({
          "target_user_id": user_id,
          "target_name": target_name,
          "before": before,
          "after": after,
        }),
      },
    )
    .await?;
  }
  txn.commit().await.map_err(db_error("commit"))?;
  Ok(msg!(perm_done_role, role: role_slug(role)))
}

/// Allow or stop an adder recording rent they kept back. Returns a short description
/// for the toast. Setting the same value again changes (and logs) nothing.
pub async fn set_can_withhold(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  user_id: &str,
  target_name: Option<&str>,
  can_withhold: bool,
) -> Result<Msg, Msg> {
  let label = target_name
    .filter(|s| !s.trim().is_empty())
    .unwrap_or(user_id);
  let txn = db.begin().await.map_err(db_error("begin"))?;
  let existing = user_permissions::Entity::find_by_id(user_id.to_owned())
    .lock_exclusive()
    .one(&txn)
    .await
    .map_err(db_error("load by id"))?
    .ok_or_else(missing)?;
  if existing.role != "adder" {
    return Err(msg!(perm_err_withhold_adder));
  }
  if existing.can_withhold != can_withhold {
    let before = existing.can_withhold;
    let mut active: user_permissions::ActiveModel = existing.into();
    active.can_withhold = Set(can_withhold);
    active
      .update(&txn)
      .await
      .map_err(db_error("change permission"))?;
    let summary = if can_withhold {
      format!("Allowed {label} to withhold collected rent")
    } else {
      format!("Revoked withholding access for {label}")
    };
    audit::record(
      &txn,
      AuditEntry {
        actor,
        action: "permission.update",
        entity_type: "permission",
        entity_id: user_id.to_owned(),
        summary: &summary,
        details: json!({
          "target_user_id": user_id,
          "target_name": target_name,
          "before": { "can_withhold": before },
          "after": { "can_withhold": can_withhold },
        }),
      },
    )
    .await?;
  }
  txn.commit().await.map_err(db_error("commit"))?;
  Ok(if can_withhold {
    msg!(perm_done_withhold_on)
  } else {
    msg!(perm_done_withhold_off)
  })
}

/// Add `user_id` with `role` (`adder` / `viewer`). The caller checks that the user exists
/// on the auth server and is not an admin.
pub async fn add(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  user_id: &str,
  target_name: Option<&str>,
  role: &str,
) -> Result<Msg, Msg> {
  if !GRANTABLE.contains(&role) {
    return Err(msg!(perm_err_grantable));
  }
  let label = target_name
    .filter(|s| !s.trim().is_empty())
    .unwrap_or(user_id);
  let txn = db.begin().await.map_err(db_error("begin"))?;
  let existing = user_permissions::Entity::find_by_id(user_id.to_owned())
    .one(&txn)
    .await
    .map_err(db_error("change permission"))?;
  if existing.is_some() {
    return Err(msg!(perm_err_listed));
  }
  user_permissions::ActiveModel {
    user_id: Set(user_id.to_owned()),
    role: Set(role.to_owned()),
    can_withhold: Set(false),
    created_at: Set(now()),
  }
  .insert(&txn)
  .await
  .map_err(db_error("change permission"))?;
  audit::record(
    &txn,
    AuditEntry {
      actor,
      action: "permission.add",
      entity_type: "permission",
      entity_id: user_id.to_owned(),
      summary: &format!("Gave {label} access as {}", role_label(role)),
      details: json!({ "target_user_id": user_id, "target_name": target_name, "role": role }),
    },
  )
  .await?;
  txn.commit().await.map_err(db_error("commit"))?;
  Ok(msg!(perm_done_added, role: role_slug(role)))
}

/// Remove `user_id`'s row: they lose access and leave the list.
pub async fn remove(
  db: &DatabaseConnection,
  actor: Actor<'_>,
  user_id: &str,
  target_name: Option<&str>,
) -> Result<Msg, Msg> {
  let label = target_name
    .filter(|s| !s.trim().is_empty())
    .unwrap_or(user_id);
  let txn = db.begin().await.map_err(db_error("begin"))?;
  let existing = by_id::<user_permissions::Entity>(&txn, user_id, missing()).await?;
  let deleted = user_permissions::Entity::delete_by_id(user_id.to_owned())
    .exec(&txn)
    .await
    .map_err(db_error("change permission"))?;
  if deleted.rows_affected == 0 {
    return Err(missing());
  }
  audit::record(
    &txn,
    AuditEntry {
      actor,
      action: "permission.remove",
      entity_type: "permission",
      entity_id: user_id.to_owned(),
      summary: &format!(
        "Removed {label} from the access list (was {})",
        role_label(&existing.role)
      ),
      details: json!({
        "target_user_id": user_id,
        "target_name": target_name,
        "deleted": { "role": existing.role, "can_withhold": existing.can_withhold },
      }),
    },
  )
  .await?;
  txn.commit().await.map_err(db_error("commit"))?;
  Ok(msg!(perm_done_removed))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::features::auth::Access;

  #[test]
  fn none_means_no_access() {
    assert_eq!(Access::parse("none"), None);
    assert_eq!(role_label("none"), "No access");
    assert_eq!(role_label("adder"), "Adder");
    for role in ROLES {
      assert_eq!(Access::parse(role).is_some(), role != "none");
    }
  }
}

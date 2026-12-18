//! Access rows for non-admin users (`user_permissions`), managed by admins from the
//! Users tab.
//!
//! `role` is plain text: `adder`, `viewer`, or `none` (access revoked, row kept so the
//! user stays listed and can be granted access again). [`super::auth::Access::parse`]
//! treats anything else as no access.

use sea_orm::{ActiveModelTrait, DatabaseConnection, EntityTrait, QueryOrder, Set};

use crate::entities::user_permissions;

/// The roles an admin can set.
pub const ROLES: [&str; 3] = ["adder", "viewer", "none"];

/// Label for a role value (`none` and unknown values read as no access).
pub fn role_label(role: &str) -> &'static str {
  match role {
    "adder" => "Adder",
    "viewer" => "Viewer",
    _ => "No access",
  }
}

/// Every managed user, oldest first.
pub async fn list(db: &DatabaseConnection) -> Result<Vec<user_permissions::Model>, String> {
  user_permissions::Entity::find()
    .order_by_asc(user_permissions::Column::CreatedAt)
    .order_by_asc(user_permissions::Column::UserId)
    .all(db)
    .await
    .map_err(|e| {
      eprintln!("loading permissions failed: {e}");
      "Database error, try again.".to_owned()
    })
}

/// Set an existing row's role. Only users already listed can be changed. Returns a
/// short description for the toast.
pub async fn set_role(
  db: &DatabaseConnection,
  user_id: &str,
  role: &str,
) -> Result<String, String> {
  if !ROLES.contains(&role) {
    return Err("Unknown access level.".to_owned());
  }
  let db_error = |e: sea_orm::DbErr| {
    eprintln!("updating permission failed: {e}");
    "Database error, try again.".to_owned()
  };
  let existing = user_permissions::Entity::find_by_id(user_id.to_owned())
    .one(db)
    .await
    .map_err(db_error)?
    .ok_or_else(|| "This user is no longer listed.".to_owned())?;
  if existing.role != role {
    let mut active: user_permissions::ActiveModel = existing.into();
    active.role = Set(role.to_owned());
    active.update(db).await.map_err(db_error)?;
  }
  Ok(format!("Access set to {}.", role_label(role)))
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

//! Access for non-admin users (`role`: `adder` or `viewer`). Auth-server admins
//! need no row.

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "user_permissions")]
pub struct Model {
  #[sea_orm(primary_key, auto_increment = false, column_type = "Text")]
  pub user_id: String,
  #[sea_orm(column_type = "Text")]
  pub role: String,
  /// An adder may record rent they collected and kept back (`collector_holds`).
  pub can_withhold: bool,
  pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

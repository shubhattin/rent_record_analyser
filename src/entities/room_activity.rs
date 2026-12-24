//! Who did what on the rooms page (assignments, renter edits, uploads, ...).
//! No foreign keys: entries stay after what they describe is deleted.

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "room_activity")]
pub struct Model {
  #[sea_orm(primary_key)]
  pub id: i32,
  #[sea_orm(column_type = "Text")]
  pub user_id: String,
  #[sea_orm(column_type = "Text")]
  pub action: String,
  #[sea_orm(column_type = "Text")]
  pub summary: String,
  #[sea_orm(column_type = "String(StringLen::N(3))", nullable)]
  pub room_code: Option<String>,
  pub renter_id: Option<i32>,
  pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

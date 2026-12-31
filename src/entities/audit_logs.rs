//! Admin-only log of every write: who, what, and the structured `details`
//! (JSON). No foreign keys: entries stay after what they describe is deleted.

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "audit_logs")]
pub struct Model {
  #[sea_orm(primary_key)]
  pub id: i64,
  #[sea_orm(column_type = "Text")]
  pub actor_id: String,
  #[sea_orm(column_type = "Text")]
  pub actor_role: String,
  #[sea_orm(column_type = "Text")]
  pub action: String,
  #[sea_orm(column_type = "Text")]
  pub entity_type: String,
  #[sea_orm(column_type = "Text")]
  pub entity_id: String,
  #[sea_orm(column_type = "Text")]
  pub summary: String,
  #[sea_orm(column_type = "JsonBinary")]
  pub details: Json,
  pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

//! A renter's phone numbers. At most one per renter is `is_primary`;
//! `renters.phone` is a copy of it (see `features::rooms::sync_primary_phone`).

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "renter_phones")]
pub struct Model {
  #[sea_orm(primary_key)]
  pub id: i32,
  pub renter_id: i32,
  #[sea_orm(column_type = "Text")]
  pub phone: String,
  /// Whose or what it is: `Wife`, `Son`, `WhatsApp`.
  #[sea_orm(column_type = "Text", nullable)]
  pub label: Option<String>,
  pub is_primary: bool,
  #[sea_orm(column_type = "Text")]
  pub created_by: String,
  pub created_at: DateTimeWithTimeZone,
  pub updated_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

//! A permanent rent change of a stay: `monthly_rent` (whole rupees) applies from
//! `effective_month` (`YYYY-MM`) on, until the next change. One per stay and month.

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "tenancy_rent_changes")]
pub struct Model {
  #[sea_orm(primary_key)]
  pub id: i32,
  pub tenancy_id: i32,
  #[sea_orm(column_type = "Char(Some(7))")]
  pub effective_month: String,
  pub monthly_rent: i32,
  #[sea_orm(column_type = "Text", nullable)]
  pub reason: Option<String>,
  #[sea_orm(column_type = "Text")]
  pub created_by: String,
  pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

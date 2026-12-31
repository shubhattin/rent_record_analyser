//! A room that can be rented out, keyed by its code (floor digit + number, e.g.
//! `03`, `14`). `rentable = false` rooms (with an optional `usage` label) are
//! kept out of vacancy counts.

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "rooms")]
pub struct Model {
  #[sea_orm(
    primary_key,
    auto_increment = false,
    column_type = "String(StringLen::N(3))"
  )]
  pub code: String,
  pub rentable: bool,
  #[sea_orm(column_type = "Text", nullable)]
  pub usage: Option<String>,
  #[sea_orm(column_type = "Text", nullable)]
  pub notes: Option<String>,
  /// Monthly rent (₹) suggested for new stays.
  pub default_rent: Option<i32>,
  #[sea_orm(column_type = "Text", nullable)]
  pub updated_by: Option<String>,
  pub updated_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

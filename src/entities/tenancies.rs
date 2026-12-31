//! A stay: a renter in a room from `start_date` (`None` = since before
//! records) to `end_date` (`None` = still there).

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "tenancies")]
pub struct Model {
  #[sea_orm(primary_key)]
  pub id: i32,
  #[sea_orm(column_type = "String(StringLen::N(3))")]
  pub room_code: String,
  pub renter_id: i32,
  pub start_date: Option<Date>,
  pub end_date: Option<Date>,
  /// Rent (₹) from the first billed month; later changes are `tenancy_rent_changes`.
  pub monthly_rent: i32,
  /// First month charged (`YYYY-MM`).
  #[sea_orm(column_type = "Char(Some(7))")]
  pub billing_start_month: String,
  /// Last month charged (`YYYY-MM`), `None` while open.
  #[sea_orm(column_type = "Char(Some(7))", nullable)]
  pub billing_end_month: Option<String>,
  pub deposit: Option<i32>,
  pub occupants: Option<i16>,
  #[sea_orm(column_type = "Text", nullable)]
  pub notes: Option<String>,
  #[sea_orm(column_type = "Text")]
  pub created_by: String,
  pub created_at: DateTimeWithTimeZone,
  #[sea_orm(column_type = "Text", nullable)]
  pub updated_by: Option<String>,
  pub updated_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

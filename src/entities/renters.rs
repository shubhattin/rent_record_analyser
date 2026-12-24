//! A person who rents (or rented) a room. Only `name` is required. `age` is as
//! of `age_on` (the day it was entered), so the current age can be estimated.

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "renters")]
pub struct Model {
  #[sea_orm(primary_key)]
  pub id: i32,
  #[sea_orm(column_type = "Text")]
  pub name: String,
  #[sea_orm(column_type = "Text", nullable)]
  pub phone: Option<String>,
  pub dob: Option<Date>,
  pub age: Option<i16>,
  pub age_on: Option<Date>,
  #[sea_orm(column_type = "Text", nullable)]
  pub notes: Option<String>,
  #[sea_orm(column_type = "Text")]
  pub created_by: String,
  pub created_at: DateTimeWithTimeZone,
  pub updated_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

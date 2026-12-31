//! One payment record. `amount` is in whole rupees; `month` (`YYYY-MM`) is the
//! month the payment is for, `date` the day it was made. Electricity records
//! are bills paid out of the rent, so they count negatively in totals.

use sea_orm::entity::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, DeriveActiveEnum)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "rent_type")]
pub enum RentType {
  #[sea_orm(string_value = "rent")]
  Rent,
  #[sea_orm(string_value = "electricity")]
  Electricity,
}

impl RentType {
  pub fn slug(self) -> &'static str {
    match self {
      Self::Rent => "rent",
      Self::Electricity => "electricity",
    }
  }

  pub fn parse(raw: &str) -> Option<Self> {
    match raw {
      "rent" => Some(Self::Rent),
      "electricity" => Some(Self::Electricity),
      _ => None,
    }
  }

  /// Sign of the amount in totals.
  pub fn sign(self) -> i64 {
    match self {
      Self::Rent => 1,
      Self::Electricity => -1,
    }
  }
}

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "rent_data")]
pub struct Model {
  #[sea_orm(primary_key)]
  pub id: i32,
  pub amount: i32,
  pub date: Date,
  #[sea_orm(column_type = "Char(Some(7))")]
  pub month: String,
  #[sea_orm(column_type = "Text")]
  pub user_id: String,
  pub rent_type: RentType,
  /// Who paid (`None`: not linked to a renter; always `None` for electricity).
  pub renter_id: Option<i32>,
  #[sea_orm(column_type = "Text", nullable)]
  pub notes: Option<String>,
  pub created_at: DateTimeWithTimeZone,
  pub updated_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

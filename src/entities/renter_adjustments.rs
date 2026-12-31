//! A one-off change to what a renter owes for `month` (`YYYY-MM`), in whole
//! rupees. An `override` replaces the month's rent (one per renter and month); an
//! `adjustment` is a signed non-cash amount on top of it (`+` extra charge, `-`
//! waiver or write-off).

use sea_orm::entity::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, DeriveActiveEnum)]
#[sea_orm(
  rs_type = "String",
  db_type = "Enum",
  enum_name = "renter_adjustment_kind"
)]
pub enum AdjustmentKind {
  #[sea_orm(string_value = "override")]
  Override,
  #[sea_orm(string_value = "adjustment")]
  Adjustment,
}

impl AdjustmentKind {
  pub fn slug(self) -> &'static str {
    match self {
      Self::Override => "override",
      Self::Adjustment => "adjustment",
    }
  }

  pub fn label(self) -> &'static str {
    match self {
      Self::Override => "Rent override",
      Self::Adjustment => "Adjustment",
    }
  }

  pub fn parse(raw: &str) -> Option<Self> {
    match raw {
      "override" => Some(Self::Override),
      "adjustment" => Some(Self::Adjustment),
      _ => None,
    }
  }
}

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "renter_adjustments")]
pub struct Model {
  #[sea_orm(primary_key)]
  pub id: i32,
  pub renter_id: i32,
  #[sea_orm(column_type = "Char(Some(7))")]
  pub month: String,
  pub kind: AdjustmentKind,
  pub amount: i32,
  #[sea_orm(column_type = "Text", nullable)]
  pub reason: Option<String>,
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

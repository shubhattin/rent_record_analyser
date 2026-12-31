//! Rent for `month` (`YYYY-MM`) that a collector (`holder_id`, an auth-server user
//! id) kept back (`held`) or handed over later (`settled`), in whole rupees.
//! `amount` is always positive; see [`HoldKind::sign`].

use sea_orm::entity::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, DeriveActiveEnum)]
#[sea_orm(
  rs_type = "String",
  db_type = "Enum",
  enum_name = "collector_hold_kind"
)]
pub enum HoldKind {
  #[sea_orm(string_value = "held")]
  Held,
  #[sea_orm(string_value = "settled")]
  Settled,
}

impl HoldKind {
  pub fn slug(self) -> &'static str {
    match self {
      Self::Held => "held",
      Self::Settled => "settled",
    }
  }

  pub fn label(self) -> &'static str {
    match self {
      Self::Held => "Withheld",
      Self::Settled => "Handed over",
    }
  }

  pub fn parse(raw: &str) -> Option<Self> {
    match raw {
      "held" => Some(Self::Held),
      "settled" => Some(Self::Settled),
      _ => None,
    }
  }

  /// How an entry counts in what the collector currently holds.
  pub fn sign(self) -> i64 {
    match self {
      Self::Held => 1,
      Self::Settled => -1,
    }
  }
}

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "collector_holds")]
pub struct Model {
  #[sea_orm(primary_key)]
  pub id: i32,
  #[sea_orm(column_type = "Text")]
  pub holder_id: String,
  #[sea_orm(column_type = "Char(Some(7))")]
  pub month: String,
  pub date: Date,
  pub kind: HoldKind,
  pub amount: i32,
  #[sea_orm(column_type = "Text", nullable)]
  pub notes: Option<String>,
  #[sea_orm(column_type = "Text")]
  pub created_by: String,
  pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

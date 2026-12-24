//! An identity document of a renter (its pages/photos are `renter_files`).

use sea_orm::entity::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, DeriveActiveEnum)]
#[sea_orm(rs_type = "String", db_type = "Enum", enum_name = "document_type")]
pub enum DocumentType {
  #[sea_orm(string_value = "aadhaar")]
  Aadhaar,
  #[sea_orm(string_value = "pan")]
  Pan,
  #[sea_orm(string_value = "voter_id")]
  VoterId,
  #[sea_orm(string_value = "other")]
  Other,
}

impl DocumentType {
  pub const ALL: [Self; 4] = [Self::Aadhaar, Self::Pan, Self::VoterId, Self::Other];

  pub fn slug(self) -> &'static str {
    match self {
      Self::Aadhaar => "aadhaar",
      Self::Pan => "pan",
      Self::VoterId => "voter_id",
      Self::Other => "other",
    }
  }

  pub fn parse(raw: &str) -> Option<Self> {
    Self::ALL.into_iter().find(|t| t.slug() == raw)
  }

  pub fn label(self) -> &'static str {
    match self {
      Self::Aadhaar => "Aadhaar",
      Self::Pan => "PAN card",
      Self::VoterId => "Voter ID",
      Self::Other => "Other",
    }
  }
}

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "renter_documents")]
pub struct Model {
  #[sea_orm(primary_key)]
  pub id: i32,
  pub renter_id: i32,
  pub doc_type: DocumentType,
  #[sea_orm(column_type = "Text", nullable)]
  pub label: Option<String>,
  #[sea_orm(column_type = "Text", nullable)]
  pub number: Option<String>,
  #[sea_orm(column_type = "Text")]
  pub created_by: String,
  pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

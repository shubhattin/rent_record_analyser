//! A file in object storage (R2): a page of a document, or the renter's photo
//! when `document_id` is `None`.

use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "renter_files")]
pub struct Model {
  #[sea_orm(primary_key)]
  pub id: i32,
  pub renter_id: i32,
  pub document_id: Option<i32>,
  #[sea_orm(column_type = "Text", unique)]
  pub object_key: String,
  #[sea_orm(column_type = "Text")]
  pub content_type: String,
  pub size_bytes: i32,
  #[sea_orm(column_type = "Text")]
  pub created_by: String,
  pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

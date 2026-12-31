//! Records added or edited by non-admins that an admin has not approved yet (same
//! id as the `rent_data` row; deleted with it). `kind` is `new` for a payment
//! added by an adder, `edit` for an approved one an adder changed; an edit keeps
//! the approved values in `previous` (see `features::records::Snapshot`).

use sea_orm::entity::prelude::*;

pub const KIND_NEW: &str = "new";
pub const KIND_EDIT: &str = "edit";

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "verification_requests")]
pub struct Model {
  #[sea_orm(primary_key, auto_increment = false)]
  pub id: i32,
  #[sea_orm(column_type = "Text")]
  pub kind: String,
  /// Who added or edited it; `None` on requests from before this was tracked.
  #[sea_orm(column_type = "Text", nullable)]
  pub requested_by: Option<String>,
  /// The approved values an edit replaced (`kind = edit` only).
  #[sea_orm(column_type = "JsonBinary", nullable)]
  pub previous: Option<Json>,
  pub requested_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}

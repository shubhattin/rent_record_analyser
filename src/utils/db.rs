use std::env;

use sea_orm::{
  ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbErr, EntityTrait,
  PrimaryKeyTrait, prelude::DateTimeWithTimeZone,
};

pub type DbPool = DatabaseConnection;

/// Connect to Postgres (Rustls-backed when using `postgresql://…` URLs, e.g. Neon).
pub async fn connect(database_url: &str) -> Result<DbPool, DbErr> {
  match env::var("DATABASE_SCHEMA")
    .ok()
    .filter(|s| !s.trim().is_empty())
  {
    Some(schema) => {
      let connect_options = ConnectOptions::new(database_url)
        .set_schema_search_path(schema)
        .to_owned();
      Database::connect(connect_options).await
    }
    None => Database::connect(database_url).await,
  }
}

pub fn now() -> DateTimeWithTimeZone {
  chrono::Utc::now().fixed_offset()
}

/// Logs a failed query as `action`; the user only sees a generic message.
pub fn db_error(action: &str) -> impl Fn(DbErr) -> String {
  move |e| {
    eprintln!("{action} failed: {e}");
    "Database error, try again.".to_owned()
  }
}

/// The row with primary key `id`, or the message `missing`.
pub async fn by_id<E: EntityTrait>(
  db: &impl ConnectionTrait,
  id: impl Into<<E::PrimaryKey as PrimaryKeyTrait>::ValueType>,
  missing: &str,
) -> Result<E::Model, String> {
  let row = E::find_by_id(id).one(db).await;
  row
    .map_err(db_error("load by id"))?
    .ok_or_else(|| missing.to_owned())
}

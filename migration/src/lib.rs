pub use sea_orm_migration::prelude::*;

mod m20261214000000_initial_schema;
mod m20261224000000_rooms_renters;
mod m20261231000000_billing_and_audit;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
  fn migrations() -> Vec<Box<dyn MigrationTrait>> {
    vec![
      Box::new(m20261214000000_initial_schema::Migration),
      Box::new(m20261224000000_rooms_renters::Migration),
      Box::new(m20261231000000_billing_and_audit::Migration),
    ]
  }
}

pub use sea_orm_migration::prelude::*;

mod m20261214000000_initial_schema;
mod m20261224000000_rooms_renters;
mod m20261231000000_billing_and_audit;
mod m20261231000001_collector_holds;
mod m20261231000002_renter_phones;
mod m20261231000003_renter_address;
mod m20261231000004_review_changes;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
  fn migrations() -> Vec<Box<dyn MigrationTrait>> {
    vec![
      Box::new(m20261214000000_initial_schema::Migration),
      Box::new(m20261224000000_rooms_renters::Migration),
      Box::new(m20261231000000_billing_and_audit::Migration),
      Box::new(m20261231000001_collector_holds::Migration),
      Box::new(m20261231000002_renter_phones::Migration),
      Box::new(m20261231000003_renter_address::Migration),
      Box::new(m20261231000004_review_changes::Migration),
    ]
  }
}

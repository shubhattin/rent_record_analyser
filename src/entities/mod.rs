//! SeaORM entities (PostgreSQL). The schema is created by `migration/`.

pub mod audit_logs;
pub mod collector_holds;
pub mod others;
pub mod rent_data;
pub mod renter_adjustments;
pub mod renter_documents;
pub mod renter_files;
pub mod renter_phones;
pub mod renters;
pub mod room_activity;
pub mod rooms;
pub mod tenancies;
pub mod tenancy_rent_changes;
pub mod user_permissions;
pub mod verification_requests;

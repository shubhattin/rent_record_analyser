//! Initial schema. Earlier (Drizzle) migrations are void; this one describes the
//! tables as they stand.
//!
//! Every statement is idempotent (`IF NOT EXISTS`), so running it against a
//! database created by the old app only records it in `seaql_migrations`.
//!
//! Users live on the shared auth server, so `user_id` columns hold its ids with
//! no foreign key.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const UP: &str = r#"
DO $$ BEGIN
  CREATE TYPE public.rent_type AS ENUM ('rent', 'electricity');
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;

CREATE TABLE IF NOT EXISTS public.rent_data (
  id serial CONSTRAINT rent_data_pkey PRIMARY KEY,
  amount integer NOT NULL,
  date date NOT NULL,
  month character(7) NOT NULL,
  user_id text NOT NULL,
  rent_type public.rent_type DEFAULT 'rent' NOT NULL,
  created_at timestamp with time zone DEFAULT now() NOT NULL,
  updated_at timestamp with time zone NOT NULL,
  CONSTRAINT rent_data_month_format_check CHECK (month ~ '^[0-9]{4}-[0-9]{2}$')
);
CREATE INDEX IF NOT EXISTS rent_data_date_index ON public.rent_data USING btree (date);
CREATE INDEX IF NOT EXISTS rent_data_month_index ON public.rent_data USING btree (month);

CREATE TABLE IF NOT EXISTS public.verification_requests (
  id integer CONSTRAINT verification_requests_pkey PRIMARY KEY
    CONSTRAINT verification_requests_id_rent_data_id_fk
    REFERENCES public.rent_data (id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS public.user_permissions (
  user_id text CONSTRAINT user_permissions_pkey PRIMARY KEY,
  role text NOT NULL,
  created_at timestamp with time zone DEFAULT now() NOT NULL
);

CREATE TABLE IF NOT EXISTS public.others (
  key character varying(20) CONSTRAINT others_pkey PRIMARY KEY,
  value text NOT NULL
);
"#;

const DOWN: &str = r#"
DROP TABLE IF EXISTS public.others;
DROP TABLE IF EXISTS public.user_permissions;
DROP TABLE IF EXISTS public.verification_requests;
DROP TABLE IF EXISTS public.rent_data;
DROP TYPE IF EXISTS public.rent_type;
"#;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager.get_connection().execute_unprepared(UP).await?;
    Ok(())
  }

  async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    manager.get_connection().execute_unprepared(DOWN).await?;
    Ok(())
  }
}

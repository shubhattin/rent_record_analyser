//! Rent collected but kept back by a collector, and later handed over.
//!
//! - `user_permissions.can_withhold`: whether an adder may record their own holds
//!   (admins always can).
//! - `collector_holds`: one row per amount `held` back from a month's rent, or
//!   `settled` (handed over). `amount` is always positive; `kind` gives the sign.
//!
//! `holder_id` / `created_by` hold auth-server user ids (no foreign key).

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const UP: &str = r#"
ALTER TABLE public.user_permissions
  ADD COLUMN IF NOT EXISTS can_withhold boolean DEFAULT false NOT NULL;
UPDATE public.user_permissions SET can_withhold = false WHERE role <> 'adder' AND can_withhold;
DO $$ BEGIN
  ALTER TABLE public.user_permissions ADD CONSTRAINT user_permissions_withhold_role_check
    CHECK (role = 'adder' OR NOT can_withhold);
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;

DO $$ BEGIN
  CREATE TYPE public.collector_hold_kind AS ENUM ('held', 'settled');
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;

CREATE TABLE IF NOT EXISTS public.collector_holds (
  id serial CONSTRAINT collector_holds_pkey PRIMARY KEY,
  holder_id text NOT NULL,
  month character(7) NOT NULL,
  date date NOT NULL,
  kind public.collector_hold_kind NOT NULL,
  amount integer NOT NULL,
  notes text,
  created_by text NOT NULL,
  created_at timestamp with time zone DEFAULT now() NOT NULL,
  CONSTRAINT collector_holds_holder_check CHECK (holder_id <> ''),
  CONSTRAINT collector_holds_month_check CHECK (month ~ '^[0-9]{4}-(0[1-9]|1[0-2])$'),
  CONSTRAINT collector_holds_amount_positive_check CHECK (amount > 0)
);
CREATE INDEX IF NOT EXISTS collector_holds_holder_index
  ON public.collector_holds USING btree (holder_id, date DESC, id DESC);
CREATE INDEX IF NOT EXISTS collector_holds_month_index
  ON public.collector_holds USING btree (month);
"#;

const DOWN: &str = r#"
DROP TABLE IF EXISTS public.collector_holds;
DROP TYPE IF EXISTS public.collector_hold_kind;
ALTER TABLE public.user_permissions DROP CONSTRAINT IF EXISTS user_permissions_withhold_role_check;
ALTER TABLE public.user_permissions DROP COLUMN IF EXISTS can_withhold;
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

//! Renter billing (what each renter owes per month) and an audit log.
//!
//! - `rooms.default_rent`: rent suggested for new stays.
//! - `renters.opening_balance`: signed whole rupees carried in from before
//!   billing (`> 0` old bakaya owed, `< 0` advance credit).
//! - `tenancies`: `monthly_rent` becomes required (unknown = 0), and the stay is
//!   charged from `billing_start_month` to `billing_end_month` (NULL = open).
//!   Stays from before this migration start at `2026-12`; new ones must say.
//! - `rent_data`: the renter who paid (never for electricity) and a note.
//! - `tenancy_rent_changes`: permanent rent changes from a month onward.
//! - `renter_adjustments`: one-off monthly `override`s, or signed non-cash
//!   `adjustment`s (`+` extra, `-` waiver or write-off).
//! - Renters with stays, payments or adjustments can't be deleted
//!   (`ON DELETE RESTRICT`; stays used to be deleted with the renter).
//! - `audit_logs`: admin-only structured log (no foreign keys, so entries outlive
//!   what they describe).
//!
//! `created_by` / `updated_by` / `actor_id` hold auth-server user ids (no foreign
//! key). `down` can't restore which `monthly_rent` values were NULL: they stay 0.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const UP: &str = r#"
ALTER TABLE public.rooms ADD COLUMN IF NOT EXISTS default_rent integer;
DO $$ BEGIN
  ALTER TABLE public.rooms ADD CONSTRAINT rooms_default_rent_check
    CHECK (default_rent IS NULL OR default_rent >= 0);
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;

ALTER TABLE public.renters ADD COLUMN IF NOT EXISTS opening_balance integer DEFAULT 0 NOT NULL;

UPDATE public.tenancies SET monthly_rent = 0 WHERE monthly_rent IS NULL;
ALTER TABLE public.tenancies
  ALTER COLUMN monthly_rent SET DEFAULT 0,
  ALTER COLUMN monthly_rent SET NOT NULL;
-- The default only fills existing stays.
ALTER TABLE public.tenancies
  ADD COLUMN IF NOT EXISTS billing_start_month character(7) DEFAULT '2026-12' NOT NULL;
ALTER TABLE public.tenancies ALTER COLUMN billing_start_month DROP DEFAULT;
ALTER TABLE public.tenancies ADD COLUMN IF NOT EXISTS billing_end_month character(7);
-- Stays that had already ended before this migration must not stay open for billing:
-- ended on/after billing_start_month → billed through their move-out month;
-- ended earlier → '2026-11' (< '2026-12'), so zero months are billed.
UPDATE public.tenancies
  SET billing_end_month = CASE
    WHEN to_char(end_date, 'YYYY-MM') >= billing_start_month THEN to_char(end_date, 'YYYY-MM')
    ELSE '2026-11'
  END
  WHERE end_date IS NOT NULL AND billing_end_month IS NULL;
DO $$ BEGIN
  ALTER TABLE public.tenancies ADD CONSTRAINT tenancies_billing_start_format_check
    CHECK (billing_start_month ~ '^[0-9]{4}-[0-9]{2}$');
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;
DO $$ BEGIN
  ALTER TABLE public.tenancies ADD CONSTRAINT tenancies_billing_end_format_check
    CHECK (billing_end_month IS NULL OR billing_end_month ~ '^[0-9]{4}-[0-9]{2}$');
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;
DO $$ BEGIN
  ALTER TABLE public.tenancies ADD CONSTRAINT tenancies_billing_order_check
    CHECK (
      billing_end_month IS NULL
      OR billing_end_month >= billing_start_month
      OR (billing_start_month = '2026-12' AND billing_end_month = '2026-11')
    );
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;

-- A renter who ever had a room can't be deleted.
ALTER TABLE public.tenancies DROP CONSTRAINT IF EXISTS tenancies_renter_id_fk;
ALTER TABLE public.tenancies ADD CONSTRAINT tenancies_renter_id_fk
  FOREIGN KEY (renter_id) REFERENCES public.renters (id) ON DELETE RESTRICT;

ALTER TABLE public.rent_data ADD COLUMN IF NOT EXISTS renter_id integer
  CONSTRAINT rent_data_renter_id_fk REFERENCES public.renters (id) ON DELETE RESTRICT;
ALTER TABLE public.rent_data ADD COLUMN IF NOT EXISTS notes text;
DO $$ BEGIN
  ALTER TABLE public.rent_data ADD CONSTRAINT rent_data_amount_positive_check
    CHECK (amount > 0);
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;
DO $$ BEGIN
  ALTER TABLE public.rent_data ADD CONSTRAINT rent_data_electricity_no_renter_check
    CHECK (rent_type <> 'electricity' OR renter_id IS NULL);
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;
CREATE INDEX IF NOT EXISTS rent_data_renter_month_index
  ON public.rent_data USING btree (renter_id, month) WHERE renter_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS public.tenancy_rent_changes (
  id serial CONSTRAINT tenancy_rent_changes_pkey PRIMARY KEY,
  tenancy_id integer NOT NULL
    CONSTRAINT tenancy_rent_changes_tenancy_id_fk REFERENCES public.tenancies (id) ON DELETE CASCADE,
  effective_month character(7) NOT NULL,
  monthly_rent integer NOT NULL,
  reason text,
  created_by text NOT NULL,
  created_at timestamp with time zone DEFAULT now() NOT NULL,
  CONSTRAINT tenancy_rent_changes_month_check CHECK (effective_month ~ '^[0-9]{4}-[0-9]{2}$'),
  CONSTRAINT tenancy_rent_changes_amount_check CHECK (monthly_rent >= 0),
  CONSTRAINT tenancy_rent_changes_unique UNIQUE (tenancy_id, effective_month)
);
CREATE INDEX IF NOT EXISTS tenancy_rent_changes_tenancy_index
  ON public.tenancy_rent_changes USING btree (tenancy_id);

DO $$ BEGIN
  CREATE TYPE public.renter_adjustment_kind AS ENUM ('override', 'adjustment');
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;

CREATE TABLE IF NOT EXISTS public.renter_adjustments (
  id serial CONSTRAINT renter_adjustments_pkey PRIMARY KEY,
  renter_id integer NOT NULL
    CONSTRAINT renter_adjustments_renter_id_fk REFERENCES public.renters (id) ON DELETE RESTRICT,
  month character(7) NOT NULL,
  kind public.renter_adjustment_kind NOT NULL,
  amount integer NOT NULL,
  reason text,
  created_by text NOT NULL,
  created_at timestamp with time zone DEFAULT now() NOT NULL,
  updated_by text,
  updated_at timestamp with time zone DEFAULT now() NOT NULL,
  CONSTRAINT renter_adjustments_month_check CHECK (month ~ '^[0-9]{4}-[0-9]{2}$'),
  CONSTRAINT renter_adjustments_amount_check CHECK (
    (kind = 'override' AND amount >= 0) OR (kind = 'adjustment' AND amount <> 0)
  )
);
-- For a table created before this was RESTRICT.
ALTER TABLE public.renter_adjustments DROP CONSTRAINT IF EXISTS renter_adjustments_renter_id_fk;
ALTER TABLE public.renter_adjustments ADD CONSTRAINT renter_adjustments_renter_id_fk
  FOREIGN KEY (renter_id) REFERENCES public.renters (id) ON DELETE RESTRICT;
CREATE INDEX IF NOT EXISTS renter_adjustments_renter_month_index
  ON public.renter_adjustments USING btree (renter_id, month);
-- One override per renter and month; adjustments can repeat.
CREATE UNIQUE INDEX IF NOT EXISTS renter_adjustments_override_unique
  ON public.renter_adjustments USING btree (renter_id, month) WHERE kind = 'override';

CREATE TABLE IF NOT EXISTS public.audit_logs (
  id bigserial CONSTRAINT audit_logs_pkey PRIMARY KEY,
  actor_id text NOT NULL,
  actor_role text NOT NULL,
  action text NOT NULL,
  entity_type text NOT NULL,
  entity_id text NOT NULL,
  summary text NOT NULL,
  details jsonb DEFAULT '{}'::jsonb NOT NULL,
  created_at timestamp with time zone DEFAULT now() NOT NULL
);
CREATE INDEX IF NOT EXISTS audit_logs_created_index
  ON public.audit_logs USING btree (created_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS audit_logs_actor_index
  ON public.audit_logs USING btree (actor_id, created_at DESC);
CREATE INDEX IF NOT EXISTS audit_logs_entity_index
  ON public.audit_logs USING btree (entity_type, entity_id);
CREATE INDEX IF NOT EXISTS audit_logs_action_index ON public.audit_logs USING btree (action);
"#;

const DOWN: &str = r#"
DROP TABLE IF EXISTS public.audit_logs;
DROP TABLE IF EXISTS public.renter_adjustments;
DROP TYPE IF EXISTS public.renter_adjustment_kind;
DROP TABLE IF EXISTS public.tenancy_rent_changes;

DROP INDEX IF EXISTS public.rent_data_renter_month_index;
ALTER TABLE public.rent_data
  DROP CONSTRAINT IF EXISTS rent_data_electricity_no_renter_check,
  DROP CONSTRAINT IF EXISTS rent_data_amount_positive_check,
  DROP COLUMN IF EXISTS notes,
  DROP COLUMN IF EXISTS renter_id;

ALTER TABLE public.tenancies DROP CONSTRAINT IF EXISTS tenancies_renter_id_fk;
ALTER TABLE public.tenancies ADD CONSTRAINT tenancies_renter_id_fk
  FOREIGN KEY (renter_id) REFERENCES public.renters (id) ON DELETE CASCADE;

ALTER TABLE public.tenancies
  DROP CONSTRAINT IF EXISTS tenancies_billing_order_check,
  DROP CONSTRAINT IF EXISTS tenancies_billing_end_format_check,
  DROP CONSTRAINT IF EXISTS tenancies_billing_start_format_check,
  DROP COLUMN IF EXISTS billing_end_month,
  DROP COLUMN IF EXISTS billing_start_month,
  ALTER COLUMN monthly_rent DROP NOT NULL,
  ALTER COLUMN monthly_rent DROP DEFAULT;

ALTER TABLE public.renters DROP COLUMN IF EXISTS opening_balance;

ALTER TABLE public.rooms
  DROP CONSTRAINT IF EXISTS rooms_default_rent_check,
  DROP COLUMN IF EXISTS default_rent;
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

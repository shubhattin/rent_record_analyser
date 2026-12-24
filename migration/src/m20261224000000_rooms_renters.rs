//! Rooms, renters, their documents and stays, plus an activity log.
//!
//! - `rooms`: one row per rentable-sized room, keyed by its code (floor digit +
//!   floor-indexed number: `01`–`07` on the ground floor, `11`–`16` on the
//!   first). Bathrooms, kitchen, puja room and stairs only exist in the floor
//!   plan drawing (`src/features/floor_plan.rs`), not here.
//! - `renters`: people; only the name is required.
//! - `renter_documents` (Aadhaar, PAN, voter ID, other) and `renter_files`
//!   (objects in R2; `document_id` NULL = the renter's photo).
//! - `tenancies`: a renter in a room from `start_date` (NULL = since before
//!   records) to `end_date` (NULL = still there).
//! - `room_activity`: who did what (no foreign keys, so entries outlive what
//!   they describe).
//!
//! `user_id` / `created_by` columns hold auth-server user ids (no foreign key).
//! The seed inserts the rooms only if missing; 11 and 16 start as not rentable.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const UP: &str = r#"
CREATE TABLE IF NOT EXISTS public.rooms (
  code character varying(3) CONSTRAINT rooms_pkey PRIMARY KEY,
  rentable boolean DEFAULT true NOT NULL,
  usage text,
  notes text,
  updated_by text,
  updated_at timestamp with time zone DEFAULT now() NOT NULL,
  CONSTRAINT rooms_code_format_check CHECK (code ~ '^[0-9]{2,3}$')
);

CREATE TABLE IF NOT EXISTS public.renters (
  id serial CONSTRAINT renters_pkey PRIMARY KEY,
  name text NOT NULL,
  phone text,
  dob date,
  age smallint,
  age_on date,
  notes text,
  created_by text NOT NULL,
  created_at timestamp with time zone DEFAULT now() NOT NULL,
  updated_at timestamp with time zone DEFAULT now() NOT NULL,
  CONSTRAINT renters_age_check CHECK (age IS NULL OR (age >= 0 AND age <= 130))
);

DO $$ BEGIN
  CREATE TYPE public.document_type AS ENUM ('aadhaar', 'pan', 'voter_id', 'other');
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;

CREATE TABLE IF NOT EXISTS public.renter_documents (
  id serial CONSTRAINT renter_documents_pkey PRIMARY KEY,
  renter_id integer NOT NULL
    CONSTRAINT renter_documents_renter_id_fk REFERENCES public.renters (id) ON DELETE CASCADE,
  doc_type public.document_type NOT NULL,
  label text,
  number text,
  created_by text NOT NULL,
  created_at timestamp with time zone DEFAULT now() NOT NULL
);
CREATE INDEX IF NOT EXISTS renter_documents_renter_index ON public.renter_documents USING btree (renter_id);

CREATE TABLE IF NOT EXISTS public.renter_files (
  id serial CONSTRAINT renter_files_pkey PRIMARY KEY,
  renter_id integer NOT NULL
    CONSTRAINT renter_files_renter_id_fk REFERENCES public.renters (id) ON DELETE CASCADE,
  document_id integer
    CONSTRAINT renter_files_document_id_fk REFERENCES public.renter_documents (id) ON DELETE CASCADE,
  object_key text NOT NULL CONSTRAINT renter_files_object_key_unique UNIQUE,
  content_type text NOT NULL,
  size_bytes integer NOT NULL,
  created_by text NOT NULL,
  created_at timestamp with time zone DEFAULT now() NOT NULL
);
CREATE INDEX IF NOT EXISTS renter_files_renter_index ON public.renter_files USING btree (renter_id);
CREATE INDEX IF NOT EXISTS renter_files_document_index ON public.renter_files USING btree (document_id);

CREATE TABLE IF NOT EXISTS public.tenancies (
  id serial CONSTRAINT tenancies_pkey PRIMARY KEY,
  room_code character varying(3) NOT NULL
    CONSTRAINT tenancies_room_code_fk REFERENCES public.rooms (code) ON UPDATE CASCADE ON DELETE RESTRICT,
  renter_id integer NOT NULL
    CONSTRAINT tenancies_renter_id_fk REFERENCES public.renters (id) ON DELETE CASCADE,
  start_date date,
  end_date date,
  monthly_rent integer,
  deposit integer,
  occupants smallint,
  notes text,
  created_by text NOT NULL,
  created_at timestamp with time zone DEFAULT now() NOT NULL,
  updated_by text,
  updated_at timestamp with time zone DEFAULT now() NOT NULL,
  CONSTRAINT tenancies_dates_check CHECK (start_date IS NULL OR end_date IS NULL OR end_date >= start_date),
  CONSTRAINT tenancies_amounts_check CHECK ((monthly_rent IS NULL OR monthly_rent >= 0) AND (deposit IS NULL OR deposit >= 0)),
  CONSTRAINT tenancies_occupants_check CHECK (occupants IS NULL OR (occupants >= 1 AND occupants <= 50))
);
CREATE INDEX IF NOT EXISTS tenancies_room_index ON public.tenancies USING btree (room_code);
CREATE INDEX IF NOT EXISTS tenancies_renter_index ON public.tenancies USING btree (renter_id);
-- A renter has at most one open stay per room.
CREATE UNIQUE INDEX IF NOT EXISTS tenancies_open_unique
  ON public.tenancies USING btree (room_code, renter_id) WHERE end_date IS NULL;

CREATE TABLE IF NOT EXISTS public.room_activity (
  id serial CONSTRAINT room_activity_pkey PRIMARY KEY,
  user_id text NOT NULL,
  action text NOT NULL,
  summary text NOT NULL,
  room_code character varying(3),
  renter_id integer,
  created_at timestamp with time zone DEFAULT now() NOT NULL
);
CREATE INDEX IF NOT EXISTS room_activity_created_index ON public.room_activity USING btree (created_at);
CREATE INDEX IF NOT EXISTS room_activity_renter_index ON public.room_activity USING btree (renter_id);
CREATE INDEX IF NOT EXISTS room_activity_room_index ON public.room_activity USING btree (room_code);

INSERT INTO public.rooms (code, rentable) VALUES
  ('01', true), ('02', true), ('03', true), ('04', true), ('05', true), ('06', true), ('07', true),
  ('11', false), ('12', true), ('13', true), ('14', true), ('15', true), ('16', false)
ON CONFLICT (code) DO NOTHING;
"#;

const DOWN: &str = r#"
DROP TABLE IF EXISTS public.room_activity;
DROP TABLE IF EXISTS public.tenancies;
DROP TABLE IF EXISTS public.renter_files;
DROP TABLE IF EXISTS public.renter_documents;
DROP TYPE IF EXISTS public.document_type;
DROP TABLE IF EXISTS public.renters;
DROP TABLE IF EXISTS public.rooms;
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

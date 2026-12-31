//! Several phone numbers per renter (`renter_phones`), each with an optional
//! label (`Wife`, `WhatsApp`). At most one is the primary number;
//! `renters.phone` stays as a copy of it. Numbers already in `renters.phone`
//! become the primary ones.
//!
//! `created_by` holds an auth-server user id (no foreign key).

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const UP: &str = r#"
CREATE TABLE IF NOT EXISTS public.renter_phones (
  id serial CONSTRAINT renter_phones_pkey PRIMARY KEY,
  renter_id integer NOT NULL
    CONSTRAINT renter_phones_renter_id_fk
    REFERENCES public.renters (id) ON DELETE CASCADE,
  phone text NOT NULL,
  label text,
  is_primary boolean DEFAULT false NOT NULL,
  created_by text NOT NULL,
  created_at timestamp with time zone DEFAULT now() NOT NULL,
  updated_at timestamp with time zone DEFAULT now() NOT NULL,
  CONSTRAINT renter_phones_phone_nonempty_check CHECK (btrim(phone) <> '')
);
CREATE INDEX IF NOT EXISTS renter_phones_renter_index
  ON public.renter_phones USING btree (renter_id);
-- At most one primary number per renter.
CREATE UNIQUE INDEX IF NOT EXISTS renter_phones_primary_unique
  ON public.renter_phones USING btree (renter_id)
  WHERE is_primary;

INSERT INTO public.renter_phones (renter_id, phone, is_primary, created_by, created_at, updated_at)
SELECT r.id, r.phone, true, r.created_by, r.created_at, r.updated_at
FROM public.renters r
WHERE r.phone IS NOT NULL AND btrim(r.phone) <> ''
  AND NOT EXISTS (SELECT 1 FROM public.renter_phones p WHERE p.renter_id = r.id);
"#;

const DOWN: &str = r#"
DROP TABLE IF EXISTS public.renter_phones;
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

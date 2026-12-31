//! What a pending review is about: a new payment (`kind = 'new'`) or an adder's
//! edit of an approved one (`kind = 'edit'`, with `previous` holding the approved
//! values so an admin can compare, or put them back). `requested_by` is who
//! added or edited it (`NULL` on rows from before this migration).

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const UP: &str = r#"
ALTER TABLE public.verification_requests
  ADD COLUMN IF NOT EXISTS kind text NOT NULL DEFAULT 'new'
    CONSTRAINT verification_requests_kind_check CHECK (kind IN ('new', 'edit')),
  ADD COLUMN IF NOT EXISTS requested_by text,
  ADD COLUMN IF NOT EXISTS previous jsonb,
  ADD COLUMN IF NOT EXISTS requested_at timestamp with time zone NOT NULL DEFAULT now();

DO $$
BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_constraint WHERE conname = 'verification_requests_previous_check'
  ) THEN
    ALTER TABLE public.verification_requests
      ADD CONSTRAINT verification_requests_previous_check
      CHECK ((kind = 'edit') = (previous IS NOT NULL));
  END IF;
END $$;
"#;

const DOWN: &str = r#"
ALTER TABLE public.verification_requests
  DROP CONSTRAINT IF EXISTS verification_requests_previous_check,
  DROP COLUMN IF EXISTS requested_at,
  DROP COLUMN IF EXISTS previous,
  DROP COLUMN IF EXISTS requested_by,
  DROP COLUMN IF EXISTS kind;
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

//! Audit logs page (`/audit`, admins only; linked from the account menu): every
//! change with who made it, newest first, filtered by what was changed. Each entry
//! expands to its structured details (JSON) through a native `<details>`.

use chrono::FixedOffset;
use sea_orm::prelude::DateTimeWithTimeZone;
use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, shard, signal},
  view::{View, attributes, component, view},
};

use crate::components::app_header::app_header;
use crate::components::badge::{BadgeVariant, badge};
use crate::components::button::{ButtonVariant, button};
use crate::components::empty::empty;
use crate::components::segments::{SEGMENT, SEGMENTS};
use crate::features::audit::{self, AuditFilter, ENTITY_TYPES};
use crate::features::auth::{Viewer, require_admin, user_names};
use crate::features::lang::{date_label, time_label};
use crate::state::AppState;
use crate::{t, tr};

const PAGE: usize = 40;
const LIMIT_MAX: usize = 2000;

/// `31 Dec 2026, 4:58 PM` in India time.
fn when(cx: &Cx, at: &DateTimeWithTimeZone) -> String {
  let ist = FixedOffset::east_opt(5 * 3600 + 30 * 60).expect("valid offset");
  let at = at.with_timezone(&ist);
  format!(
    "{}, {}",
    date_label(cx, at.date_naive()),
    time_label(cx, at)
  )
}

/// Label and colors of the actor's role badge.
fn role_badge(cx: &Cx, role: &str) -> (String, &'static str) {
  match role {
    "admin" => (
      tr!(cx, access_role, role),
      "border-primary/30 bg-primary/10 text-primary",
    ),
    "adder" => (
      tr!(cx, access_role, role),
      "border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-400",
    ),
    other => (other.to_owned(), "text-muted-foreground"),
  }
}

/// The `/audit` page body: header, title, the log.
#[component]
pub async fn audit_view(
  cx: &Cx,
  viewer: &Viewer,
  /// A slug from [`ENTITY_TYPES`].
  initial_entity: String,
) -> Result<impl View> {
  let entity_type = signal(cx, move || initial_entity);
  Ok(view! {
    <div class="app-backdrop flex min-h-svh flex-col bg-background text-foreground">
        app_header(viewer: viewer, wide: true)
        <main
            class="mx-auto flex w-full max-w-6xl flex-1 flex-col gap-5 px-4 pt-5 pb-12"
        >
            <div class="fade-in flex flex-col gap-1">
                <a
                    href="/"
                    class="inline-flex w-fit items-center gap-1 text-sm text-muted-foreground transition-colors hover:text-foreground"
                >
                    icon(
                        data: iconify_icon!("lucide:arrow-left"),
                        attrs: attributes! { class="size-4" }
                    )
                    (t!(header_ledger))
                </a>
                <h1 class="text-2xl font-semibold tracking-tight">
                    (t!(header_audit_logs))
                </h1>
                <p class="text-sm text-muted-foreground">(t!(audit_intro))</p>
            </div>
            <div class="fade-in">audit_panel(entity_type: entity_type.clone())</div>
        </main>
    </div>
})
}

#[shard]
pub async fn audit_panel(cx: &Cx, entity_type: Signal<String>) -> Result<impl View> {
  require_admin(cx).await?;
  let limit = signal(cx, || PAGE);
  let shown = limit.get().clamp(1, LIMIT_MAX);
  let filter = AuditFilter {
    entity_type: Some(entity_type.get()),
    action: None,
    actor_id: None,
  };
  let db = &context::<AppState>(cx).db;
  let loaded = audit::list(db, &filter, shown as u64).await;
  let error = loaded.as_ref().err().map(|e| e.text(cx));
  let load_failed = tr!(cx, audit_load_failed);
  let no_entries = tr!(cx, audit_empty);
  let no_entries_hint = tr!(cx, audit_empty_hint);
  let (rows, total) = loaded.unwrap_or_default();
  let count = rows.len();
  let remaining = total.saturating_sub(count as u64);
  // At the cap a larger limit changes nothing.
  let more = remaining > 0 && shown < LIMIT_MAX;
  let mut actor_ids: Vec<&str> = rows.iter().map(|r| r.actor_id.as_str()).collect();
  actor_ids.sort_unstable();
  actor_ids.dedup();
  let names = user_names(cx, &actor_ids).await;

  Ok(view! {
    <div class="flex flex-col gap-3">
        <div class="flex flex-wrap items-center justify-between gap-3">
            <div
                class=(SEGMENTS)
                role="group"
                aria-label=(t!(records_filter_label, group: "type"))
            >
                for entity in ENTITY_TYPES {
                    let slug = entity.to_owned();
                    <button
                        type="button"
                        class=(SEGMENT)
                        :aria-pressed=$(if entity_type.get() == slug {
                            "true"
                        } else {
                            "false"
                        })
                        @click=$(|_e: Event| {
                            limit.set(PAGE);
                            entity_type.set(slug.clone());
                            let _js = raw!(
                                "window.history.replaceState(null, '', '/audit?entity=' + encodeURIComponent(${slug}.toString()))",
                                (),
                            );
                        })
                    >
                        (t!(audit_entity, entity))
                    </button>
                }
            </div>
            if error.is_none() {
                <p class="text-xs text-muted-foreground tabular-nums">
                    (t!(audit_shown, shown: count, total))
                </p>
            }
        </div>
        <div class="overflow-hidden rounded-xl border bg-card shadow-xs">
            if let Some(error) = &error {
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: &load_failed,
                    description: Some(error.as_str())
                )
            } else if rows.is_empty() {
                empty(
                    icon_data: iconify_icon!("lucide:scroll-text"),
                    title: &no_entries,
                    description: Some(no_entries_hint.as_str())
                )
            } else {
                <ol class="flex flex-col divide-y">
                    #[key(row.id)]
                    for row in &rows {
                        let who = names
                            .get(&row.actor_id)
                            .cloned()
                            .unwrap_or_else(|| tr!(cx, common_someone));
                        let at = when(cx, &row.created_at);
                        let (role, role_class) = role_badge(cx, &row.actor_role);
                        let details = audit::pretty_details(&row.details);
                        <li class="flex flex-col gap-2 px-4 py-3">
                            <div class="flex flex-wrap items-center gap-x-2 gap-y-1">
                                <span class="text-sm font-medium">(&who)</span>
                                badge(
                                    variant: BadgeVariant::Outline,
                                    attrs: attributes! { class=(role_class) },
                                    (role)
                                )
                                <span
                                    class="text-xs text-muted-foreground tabular-nums sm:ml-auto"
                                >
                                    (&at)
                                </span>
                            </div>
                            <p class="text-sm break-words">(&row.summary)</p>
                            <div class="flex flex-wrap items-center gap-2">
                                badge(
                                    variant: BadgeVariant::Secondary,
                                    attrs: attributes! { class="font-mono" },
                                    (&row.action)
                                )
                                <span
                                    class="min-w-0 font-mono text-xs break-all text-muted-foreground"
                                >
                                    (&row.entity_type)
                                    " #"
                                    (&row.entity_id)
                                </span>
                            </div>
                            <details class="text-xs">
                                <summary
                                    class="w-fit cursor-pointer rounded-sm text-muted-foreground transition-colors outline-none hover:text-foreground focus-visible:ring-[3px] focus-visible:ring-ring/50"
                                >
                                    (t!(audit_details))
                                </summary>
                                <pre
                                    class="mt-2 overflow-x-auto rounded-lg bg-muted/60 p-3 font-mono text-xs leading-relaxed"
                                >
                                    (&details)
                                </pre>
                            </details>
                        </li>
                    }
                </ol>
            }
        </div>
        if more {
            <div class="flex justify-center">
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        @click=$(|_e: Event| limit.set(limit.get() + PAGE))
                    },
                    (t!(common_load_more))
                )
            </div>
        }
    </div>
})
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::features::lang::{Lang, plain, test_cx};

  #[test]
  fn times_are_in_india_time() {
    let at = DateTimeWithTimeZone::parse_from_rfc3339("2026-12-31T11:28:00Z").unwrap();
    let cx = &test_cx(Lang::En);
    assert_eq!(plain(when(cx, &at)), "31 Dec 2026, 4:58 PM");
    let next_day = DateTimeWithTimeZone::parse_from_rfc3339("2026-12-31T18:35:00Z").unwrap();
    assert_eq!(plain(when(cx, &next_day)), "1 Jan 2027, 12:05 AM");
  }
}

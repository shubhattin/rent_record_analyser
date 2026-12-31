//! Who did what: the Activity view (everything, newest first, "Load more")
//! and the short lists in the room and renter panels.

use std::collections::HashMap;

use chrono::FixedOffset;
use topcoat::{
  Result,
  context::{Cx, context},
  icon::{IconData, icon, iconify::iconify_icon},
  runtime::{Event, Signal, shard, signal},
  view::{View, attributes, component, view},
};

use crate::components::button::{ButtonVariant, button};
use crate::components::empty::empty;
use crate::entities::room_activity;
use crate::features::auth::{require_access, user_names};
use crate::features::lang::date_label;
use crate::features::rooms::{self, ActivityScope};
use crate::state::AppState;
use crate::{t, tr};

const PAGE: usize = 40;
const LIMIT_MAX: usize = 2000;

fn action_icon(action: &str) -> IconData {
  match action {
    "assign" => iconify_icon!("lucide:log-in"),
    "stay_end" => iconify_icon!("lucide:log-out"),
    "transfer" => iconify_icon!("lucide:arrow-right-left"),
    "stay_update" | "renter_update" => iconify_icon!("lucide:pencil"),
    "stay_delete" | "renter_delete" | "document_delete" | "file_delete" | "photo_remove" => {
      iconify_icon!("lucide:trash-2")
    }
    "renter_create" => iconify_icon!("lucide:user-plus"),
    "phone_add" => iconify_icon!("lucide:phone"),
    "phone_update" => iconify_icon!("lucide:pencil"),
    "phone_primary" => iconify_icon!("lucide:star"),
    "phone_delete" => iconify_icon!("lucide:phone-off"),
    "document_add" | "file_add" => iconify_icon!("lucide:file-plus"),
    "photo_set" => iconify_icon!("lucide:camera"),
    "room_update" => iconify_icon!("lucide:settings-2"),
    "rent_change_set" => iconify_icon!("lucide:indian-rupee"),
    // The rent before it applies again.
    "rent_change_delete" => iconify_icon!("lucide:undo-2"),
    "adjustment_add" => iconify_icon!("lucide:diff"),
    "adjustment_delete" => iconify_icon!("lucide:trash-2"),
    _ => iconify_icon!("lucide:dot"),
  }
}

/// Colours of the icon's badge: billing and phone changes stand out.
fn action_tone(action: &str) -> &'static str {
  match action {
    "rent_change_set" | "phone_add" => "bg-primary/10 text-primary",
    "adjustment_add" | "phone_primary" => "bg-amber-500/10 text-amber-700 dark:text-amber-300",
    "rent_change_delete" | "adjustment_delete" | "phone_delete" => {
      "bg-destructive/10 text-destructive"
    }
    _ => "bg-muted text-muted-foreground",
  }
}

/// `5 Mar 2026, 14:05` in India time.
fn when(cx: &Cx, entry: &room_activity::Model) -> String {
  let ist = FixedOffset::east_opt(5 * 3600 + 30 * 60).expect("valid offset");
  let at = entry.created_at.with_timezone(&ist);
  format!(
    "{}, {}",
    date_label(cx, at.date_naive()),
    at.format("%H:%M")
  )
}

/// A list of entries with who made them. `compact` for the side panels.
#[component]
pub async fn activity_list(
  cx: &Cx,
  entries: &[room_activity::Model],
  names: &HashMap<String, String>,
  #[default] compact: bool,
) -> Result<impl View> {
  Ok(view! {
    if entries.is_empty() {
        <p class="text-sm text-muted-foreground">(t!(activity_nothing))</p>
    } else {
        <ol
            class=(if compact {
                "flex flex-col gap-2.5"
            } else {
                "flex flex-col divide-y"
            })
        >
            #[key(entry.id)]
            for entry in entries {
                let who = names
                    .get(&entry.user_id)
                    .cloned()
                    .unwrap_or_else(|| tr!(cx, common_someone));
                let at = when(cx, entry);
                <li
                    class=(if compact { "flex gap-2.5" } else { "flex gap-3 px-4 py-3" })
                >
                    <span
                        class=(topcoat::view::class!(
                            "mt-0.5 inline-flex size-6 shrink-0 items-center justify-center rounded-md",
                            action_tone(&entry.action),
                        ))
                    >
                        icon(
                            data: action_icon(&entry.action),
                            attrs: attributes! { class="size-3.5" }
                        )
                    </span>
                    <div class="flex min-w-0 flex-col">
                        <span class=(if compact { "text-xs" } else { "text-sm" })>
                            (&entry.summary)
                        </span>
                        <span class="text-xs text-muted-foreground">
                            (&who)
                            " · "
                            (&at)
                        </span>
                    </div>
                </li>
            }
        </ol>
    }
})
}

#[shard]
pub async fn activity_panel(cx: &Cx, version: Signal<usize>) -> Result<impl View> {
  require_access(cx).await?;
  let _ = version.get();
  let limit = signal(cx, || PAGE);
  let shown = limit.get().clamp(1, LIMIT_MAX);
  let db = &context::<AppState>(cx).db;
  let loaded = rooms::activity(db, ActivityScope::All, shown as u64 + 1).await;
  let error = loaded.as_ref().err().map(|e| e.text(cx));
  let load_failed = tr!(cx, activity_load_failed);
  let no_changes = tr!(cx, activity_empty);
  let no_changes_hint = tr!(cx, activity_empty_hint);
  let mut entries = loaded.unwrap_or_default();
  let more = entries.len() > shown;
  entries.truncate(shown);
  let mut ids: Vec<&str> = entries.iter().map(|e| e.user_id.as_str()).collect();
  ids.sort_unstable();
  ids.dedup();
  let names = user_names(cx, &ids).await;

  Ok(view! {
    <div class="flex flex-col gap-3">
        <div class="overflow-hidden rounded-xl border bg-card shadow-xs">
            if let Some(error) = &error {
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: &load_failed,
                    description: Some(error.as_str())
                )
            } else if entries.is_empty() {
                empty(
                    icon_data: iconify_icon!("lucide:history"),
                    title: &no_changes,
                    description: Some(no_changes_hint.as_str())
                )
            } else {
                activity_list(entries: &entries, names: &names)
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

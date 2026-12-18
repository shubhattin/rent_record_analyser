//! Users tab (admins only): every user with a `user_permissions` row, their access
//! level, and a per-row menu to change it (Adder / Viewer / No access) after a
//! confirmation dialog.
//!
//! The list is a shard: after a change it re-renders through its own `refresh` signal.

use chrono::Datelike;
use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, procedure, shard, signal},
  view::{View, attributes, element_id, view},
};

use crate::components::alert_dialog::alert_dialog;
use crate::components::badge::{BadgeVariant, badge};
use crate::components::button::{ButtonSize, ButtonVariant, button, button_variants};
use crate::components::dialog::{
  dialog_content, dialog_description, dialog_footer, dialog_header, dialog_title,
};
use crate::components::dropdown_menu::{
  dropdown_menu, dropdown_menu_content, dropdown_menu_item, dropdown_menu_label,
  dropdown_menu_trigger,
};
use crate::components::empty::empty;
use crate::components::floating::FloatingAlign;
use crate::components::table::{
  table, table_body, table_cell, table_head, table_header, table_row,
};
use crate::components::toast::Toast;
use crate::features::auth::{require_admin, user_profiles};
use crate::features::permissions::{self, ROLES, role_label};
use crate::features::records::MONTH_NAMES;
use crate::state::AppState;

#[procedure]
async fn set_user_access(
  cx: &Cx,
  user_id: String,
  role: String,
) -> Result<std::result::Result<String, String>> {
  require_admin(cx).await?;
  let state = context::<AppState>(cx);
  Ok(permissions::set_role(&state.db, &user_id, &role).await)
}

#[shard]
pub async fn users_panel(cx: &Cx, toast: Signal<Toast>) -> Result<impl View> {
  require_admin(cx).await?;
  let refresh = signal(cx, || 0usize);
  let _ = refresh.get();
  let db = &context::<AppState>(cx).db;
  let loaded = permissions::list(db).await;
  let rows = loaded.as_ref().cloned().unwrap_or_default();
  let error = loaded.err();
  let ids: Vec<&str> = rows.iter().map(|r| r.user_id.as_str()).collect();
  let profiles = user_profiles(cx, &ids).await;
  let with_access = rows.iter().filter(|r| r.role != "none").count();

  // Change confirmation.
  let open = signal(cx, || false);
  let saving = signal(cx, || false);
  let c_id = signal(cx, String::new);
  let c_name = signal(cx, String::new);
  let c_role = signal(cx, String::new);
  let c_label = signal(cx, String::new);

  Ok(view! {
    <div class="flex flex-col gap-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
            <p class="text-sm text-muted-foreground">
                "Access for people who aren't admins. Adders can add rent (admins approve it); viewers can only look."
            </p>
            <p class="text-xs text-muted-foreground">
                (with_access)
                " of "
                (rows.len())
                " with access"
            </p>
        </div>

        <div class="overflow-hidden rounded-xl border bg-card shadow-xs">
            if let Some(error) = &error {
                empty(
                    icon_data: iconify_icon!("lucide:triangle-alert"),
                    title: "Couldn't load users",
                    description: Some(error.as_str())
                )
            } else if rows.is_empty() {
                empty(
                    icon_data: iconify_icon!("lucide:users"),
                    title: "No users",
                    description: Some("Nobody besides admins has access yet.")
                )
            } else {
                <div class="overflow-x-auto">
                    table(
                        table_header(
                            attrs: attributes! { class="bg-muted/40" },
                            table_row(
                                table_head("User")
                                table_head("Access")
                                table_head(
                                    attrs: attributes! { class="max-sm:hidden" },
                                    "Since"
                                )
                                table_head(
                                    attrs: attributes! { class="w-12" },
                                    <span class="sr-only">"Actions"</span>
                                )
                            )
                        )
                        table_body(
                            #[key(row.user_id.clone())]
                            for row in &rows {
                                let profile = profiles.get(&row.user_id);
                                let name = profile.map_or_else(
                                    || "Unknown user".to_owned(),
                                    |p| p.name.clone(),
                                );
                                let username = profile.and_then(|p| p.username.clone());
                                let since = row.created_at.date_naive();
                                let since = format!(
                                    "{} {} {}",
                                    since.day(),
                                    &MONTH_NAMES[since.month0() as usize][..3],
                                    since.year(),
                                );
                                let current = row.role.clone();
                                let menu = element_id(cx);
                                table_row(
                                    table_cell(
                                        <div class="flex flex-col">
                                            <span class="font-medium">(&name)</span>
                                            <span class="text-xs text-muted-foreground">
                                                if let Some(username) = &username {
                                                    "@"
                                                    (username)
                                                } else {
                                                    "Google sign-in only"
                                                }
                                            </span>
                                        </div>
                                    )
                                    table_cell(
                                        match current.as_str() {
                                            "adder" => {
                                                badge(
                                                    variant: BadgeVariant::Outline,
                                                    attrs: attributes! {
                                                        class="gap-1 border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
                                                    },
                                                    icon(
                                                        data: iconify_icon!("lucide:circle-plus"),
                                                        attrs: attributes! { class="size-3" }
                                                    )
                                                    "Adder"
                                                )
                                            }
                                            "viewer" => {
                                                badge(
                                                    variant: BadgeVariant::Outline,
                                                    attrs: attributes! {
                                                        class="gap-1 border-sky-500/30 bg-sky-500/10 text-sky-700 dark:text-sky-300"
                                                    },
                                                    icon(
                                                        data: iconify_icon!("lucide:eye"),
                                                        attrs: attributes! { class="size-3" }
                                                    )
                                                    "Viewer"
                                                )
                                            }
                                            _ => {
                                                badge(
                                                    variant: BadgeVariant::Outline,
                                                    attrs: attributes! { class="gap-1 text-muted-foreground" },
                                                    icon(
                                                        data: iconify_icon!("lucide:ban"),
                                                        attrs: attributes! { class="size-3" }
                                                    )
                                                    "No access"
                                                )
                                            }
                                        }
                                    )
                                    table_cell(
                                        attrs: attributes! {
                                            class="whitespace-nowrap text-muted-foreground tabular-nums max-sm:hidden"
                                        },
                                        (&since)
                                    )
                                    table_cell(
                                        attrs: attributes! { class="text-right" },
                                        dropdown_menu(
                                            dropdown_menu_trigger(
                                                target: &menu,
                                                attrs: attributes! {
                                                    aria-label="User actions"
                                                    class=(topcoat::view::class!(
                                                        button_variants(ButtonVariant::Ghost, ButtonSize::Icon),
                                                        "[&]:size-8",
                                                    ))
                                                },
                                                icon(
                                                    data: iconify_icon!("lucide:ellipsis-vertical"),
                                                    attrs: attributes! { class="size-4" }
                                                )
                                            )
                                            dropdown_menu_content(
                                                id: &menu,
                                                align: FloatingAlign::End,
                                                attrs: attributes! { class="w-44" },
                                                dropdown_menu_label("Set access")
                                                for role in ROLES {
                                                    let is_current = role == current;
                                                    let user_id = row.user_id.clone();
                                                    let name = name.clone();
                                                    let role_s = role.to_owned();
                                                    let label = role_label(role).to_owned();
                                                    dropdown_menu_item(
                                                        close: Some(&menu),
                                                        attrs: attributes! {
                                                            disabled=(is_current)
                                                            class=(if role == "none" {
                                                                "text-destructive hover:bg-destructive/10"
                                                            } else {
                                                                ""
                                                            })
                                                            @click=$(|_e: Event| {
                                                                c_id.set(user_id.clone());
                                                                c_name.set(name.clone());
                                                                c_role.set(role_s.clone());
                                                                c_label.set(label.clone());
                                                                open.set(true);
                                                            })
                                                        },
                                                        match role {
                                                            "adder" => {
                                                                icon(data: iconify_icon!("lucide:circle-plus"))
                                                            }
                                                            "viewer" => {
                                                                icon(data: iconify_icon!("lucide:eye"))
                                                            }
                                                            _ => {
                                                                icon(data: iconify_icon!("lucide:ban"))
                                                            }
                                                        }
                                                        (role_label(role))
                                                        if is_current {
                                                            <span class="ml-auto pl-4 text-muted-foreground">
                                                                "✓"
                                                            </span>
                                                        }
                                                    )
                                                }
                                            )
                                        )
                                    )
                                )
                            }
                        )
                    )
                </div>
            }
        </div>
    </div>

    alert_dialog(
        open: $(open.get()),
        attrs: attributes! {
            id="user-access-dialog"
            aria-labelledby="user-access-title"
            aria-describedby="user-access-description"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !saving.get() {
                    open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-md" },
            dialog_header(
                <div class="flex items-start gap-3">
                    <span
                        class="inline-flex size-9 shrink-0 items-center justify-center rounded-xl bg-primary/10 text-primary"
                    >
                        icon(
                            data: iconify_icon!("lucide:user-cog"),
                            attrs: attributes! { class="size-4" }
                        )
                    </span>
                    <div class="flex flex-col gap-1.5">
                        dialog_title(
                            attrs: attributes! { id="user-access-title" },
                            "Change access?"
                        )
                        dialog_description(
                            attrs: attributes! { id="user-access-description" },
                            "Set "
                            <span class="font-medium text-foreground">
                                $(c_name.get())
                            </span>
                            " to "
                            <span class="font-medium text-foreground">
                                $(c_label.get())
                            </span>
                            ". It applies on their next page load."
                        )
                    </div>
                </div>
            )
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(saving.get())
                        @click=$(|_e: Event| open.set(false))
                    },
                    "Cancel"
                )
                button(
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(saving.get())
                        @click=$(async |_e: Event| {
                            saving.set(true);
                            let result = set_user_access(c_id.get(), c_role.get()).await;
                            saving.set(false);
                            open.set(false);
                            if result.is_ok() {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "Access updated".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                refresh.increment();
                            } else {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "error".to_owned(),
                                        title: "Could not change access".to_owned(),
                                        description: result.unwrap_err(),
                                    },
                                );
                            }
                        })
                    },
                    <span class="contents" :hidden=$(!saving.get())>
                        icon(
                            data: iconify_icon!("lucide:loader-circle"),
                            attrs: attributes! { class="size-4 animate-spin" }
                        )
                    </span>
                    "Confirm"
                )
            )
        )
    )
})
}

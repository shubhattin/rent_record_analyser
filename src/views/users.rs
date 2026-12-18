//! Users page (`/users`, admins only; linked from the account menu): every user with a `user_permissions` row, their access
//! level, and a per-row menu to change it (Adder / Viewer / No access) or remove the
//! row. "Add user" opens a dialog that searches the auth server's users (admins and
//! users already listed are left out); picking one asks for the access level.
//! Every change goes through a confirmation dialog.
//!
//! The list is a shard: after a change it re-renders through its own `refresh` signal.
//! The search results are a nested shard that re-renders as the query or page changes.

use chrono::Datelike;
use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, procedure, record, shard, signal},
  view::{View, attributes, component, element_id, view},
};

use crate::components::alert_dialog::alert_dialog;
use crate::components::app_header::app_header;
use crate::components::badge::{BadgeVariant, badge};
use crate::components::button::{ButtonSize, ButtonVariant, button, button_variants};
use crate::components::dialog::dialog;
use crate::components::dialog::{
  dialog_content, dialog_description, dialog_footer, dialog_header, dialog_title,
};
use crate::components::dropdown_menu::{
  dropdown_menu, dropdown_menu_content, dropdown_menu_item, dropdown_menu_label,
  dropdown_menu_separator, dropdown_menu_trigger,
};
use crate::components::empty::empty;
use crate::components::floating::FloatingAlign;
use crate::components::input::input;
use crate::components::table::{
  table, table_body, table_cell, table_head, table_header, table_row,
};
use crate::components::toast::{Toast, toaster};
use crate::features::auth::{UserSearch, Viewer, require_admin, search_users, user_profiles};
use crate::features::permissions::{self, GRANTABLE, ROLES, role_label};
use crate::features::records::MONTH_NAMES;
use crate::state::AppState;

/// The `/users` page body: header, title, the managed-users list.
#[component]
pub async fn users_view(cx: &Cx, viewer: &Viewer) -> Result<impl View> {
  let toast = signal(cx, Toast::default);
  Ok(view! {
    <div class="app-backdrop flex min-h-svh flex-col bg-background text-foreground">
        app_header(viewer: viewer)
        <main
            class="mx-auto flex w-full max-w-5xl flex-1 flex-col gap-5 px-4 pt-5 pb-12"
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
                    "Ledger"
                </a>
                <h1 class="text-2xl font-semibold tracking-tight">"Users"</h1>
            </div>
            <div class="fade-in">users_panel(toast: toast.clone())</div>
        </main>
    </div>

    toaster(toast: &toast)
})
}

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

#[procedure]
async fn add_user_access(
  cx: &Cx,
  user_id: String,
  role: String,
) -> Result<std::result::Result<String, String>> {
  require_admin(cx).await?;
  let state = context::<AppState>(cx);
  // Only real, non-admin, non-banned auth-server users can be added.
  let ids = [user_id.as_str()];
  let found = search_users(
    cx,
    &UserSearch {
      query: "",
      ids: Some(&ids),
      exclude: &[],
      limit: 1,
      offset: 0,
    },
  )
  .await;
  Ok(match found {
    Ok(page) if page.users.iter().any(|u| u.id == user_id) => {
      permissions::add(&state.db, &user_id, &role).await
    }
    Ok(_) => Err("This user can't be added.".to_owned()),
    Err(e) => Err(e),
  })
}

#[procedure]
async fn remove_user_access(
  cx: &Cx,
  user_id: String,
) -> Result<std::result::Result<String, String>> {
  require_admin(cx).await?;
  let state = context::<AppState>(cx);
  Ok(permissions::remove(&state.db, &user_id).await)
}

const ROLE_BUTTON: &str = "inline-flex cursor-pointer items-center rounded-md px-3 py-1 text-xs \
  font-medium text-muted-foreground transition-colors outline-none hover:text-foreground \
  focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-pressed:bg-background \
  aria-pressed:text-foreground aria-pressed:shadow-xs";

/// The user picked in the add dialog.
#[record]
#[derive(Clone, Debug, Default)]
pub struct Picked {
  pub id: String,
  pub name: String,
  pub email: String,
}

/// Search results per page in the add dialog.
const SEARCH_PAGE: usize = 8;
/// Upper bound for the client-controlled page number.
const SEARCH_PAGE_MAX: usize = 10_000;

/// Results for the add dialog. Renders nothing while the dialog is closed.
#[shard]
async fn user_search(
  cx: &Cx,
  active: Signal<bool>,
  query: Signal<String>,
  page: Signal<usize>,
  pick: Signal<Picked>,
  pick_role: Signal<String>,
  pick_open: Signal<bool>,
) -> Result<impl View> {
  require_admin(cx).await?;
  let is_active = active.get();
  let text: String = query.get().trim().chars().take(200).collect();
  let current = page.get().clamp(1, SEARCH_PAGE_MAX);
  let (found, error) = if is_active {
    let db = &context::<AppState>(cx).db;
    match permissions::list(db).await {
      Ok(rows) => {
        let listed: Vec<&str> = rows.iter().map(|r| r.user_id.as_str()).collect();
        let search = UserSearch {
          query: &text,
          ids: None,
          exclude: &listed,
          limit: SEARCH_PAGE as u64,
          offset: ((current - 1) * SEARCH_PAGE) as u64,
        };
        match search_users(cx, &search).await {
          Ok(found) => (found, None),
          Err(e) => (Default::default(), Some(e)),
        }
      }
      Err(e) => (Default::default(), Some(e)),
    }
  } else {
    (Default::default(), None)
  };
  let total = found.total as usize;
  let pages = total.div_ceil(SEARCH_PAGE).max(1);
  let first = (current - 1) * SEARCH_PAGE + 1;
  let last = (first + found.users.len()).saturating_sub(1);
  let no_results = if text.is_empty() {
    "Everyone else already has access or is an admin.".to_owned()
  } else {
    format!("No one else matches \u{201c}{text}\u{201d}.")
  };

  Ok(view! {
    <div class="flex flex-col gap-3">
        if !is_active {

        } else if let Some(error) = &error {
            empty(
                icon_data: iconify_icon!("lucide:triangle-alert"),
                title: "Couldn't search users",
                description: Some(error.as_str()),
                attrs: attributes! { class="py-8" }
            )
        } else if found.users.is_empty() {
            empty(
                icon_data: iconify_icon!("lucide:search-x"),
                title: "No users found",
                description: Some(no_results.as_str()),
                attrs: attributes! { class="py-8" }
            )
        } else {
            <ul class="flex flex-col divide-y rounded-lg border">
                #[key(user.id.clone())]
                for user in &found.users {
                    let id = user.id.clone();
                    let name = user.name.clone();
                    let email = user.email.clone();
                    <li
                        id=(format!("found-{}", user.id))
                        class="flex items-center gap-3 px-3 py-2.5"
                    >
                        <div class="flex min-w-0 flex-1 flex-col">
                            <span class="truncate text-sm font-medium">
                                (&user.name)
                            </span>
                            <span class="truncate text-xs text-muted-foreground">
                                (&user.email)
                                if let Some(username) = &user.username {
                                    " · @"
                                    (username)
                                }
                            </span>
                        </div>
                        button(
                            variant: ButtonVariant::Outline,
                            size: ButtonSize::Sm,
                            attrs: attributes! {
                                type="button"
                                class="shrink-0 gap-1.5"
                                @click=$(|_e: Event| {
                                    pick.set(
                                        Picked {
                                            id: id.clone(),
                                            name: name.clone(),
                                            email: email.clone(),
                                        },
                                    );
                                    pick_role.set("adder".to_owned());
                                    pick_open.set(true);
                                })
                            },
                            icon(
                                data: iconify_icon!("lucide:user-plus"),
                                attrs: attributes! { class="size-3.5" }
                            )
                            "Add"
                        )
                    </li>
                }
            </ul>
            <div class="flex items-center justify-between gap-3">
                <p class="text-xs text-muted-foreground tabular-nums">
                    (first)
                    "–"
                    (last)
                    " of "
                    (total)
                </p>
                <div class="flex items-center gap-1">
                    button(
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Icon,
                        attrs: attributes! {
                            type="button"
                            aria-label="Previous page"
                            class="[&]:size-8"
                            disabled=(current <= 1)
                            @click=$(|_e: Event| if page.get() > 1 {
                                page.decrement()
                            })
                        },
                        icon(
                            data: iconify_icon!("lucide:chevron-left"),
                            attrs: attributes! { class="size-4" }
                        )
                    )
                    <span class="px-1 text-xs text-muted-foreground tabular-nums">
                        (current)
                        " / "
                        (pages)
                    </span>
                    button(
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Icon,
                        attrs: attributes! {
                            type="button"
                            aria-label="Next page"
                            class="[&]:size-8"
                            disabled=(current >= pages)
                            @click=$(|_e: Event| page.increment())
                        },
                        icon(
                            data: iconify_icon!("lucide:chevron-right"),
                            attrs: attributes! { class="size-4" }
                        )
                    )
                </div>
            </div>
        }
    </div>
})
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

  // Remove confirmation.
  let r_open = signal(cx, || false);
  let removing = signal(cx, || false);
  let r_id = signal(cx, String::new);
  let r_name = signal(cx, String::new);

  // Add: search dialog, then a confirmation with the access level.
  let add_open = signal(cx, || false);
  let query = signal(cx, String::new);
  let page = signal(cx, || 1usize);
  let pick_open = signal(cx, || false);
  let adding = signal(cx, || false);
  let pick = signal(cx, Picked::default);
  let pick_role = signal(cx, || "adder".to_owned());

  Ok(view! {
    <div class="flex flex-col gap-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
            <p class="text-sm text-muted-foreground">
                "Access for people who aren't admins. Adders can add rent (admins approve it); viewers can only look."
            </p>
            <div class="flex items-center gap-3">
                <p class="text-xs text-muted-foreground">
                    (with_access)
                    " of "
                    (rows.len())
                    " with access"
                </p>
                button(
                    size: ButtonSize::Sm,
                    attrs: attributes! {
                        type="button"
                        class="gap-1.5"
                        @click=$(|_e: Event| {
                            query.set("".to_owned());
                            page.set(1);
                            add_open.set(true);
                        })
                    },
                    icon(
                        data: iconify_icon!("lucide:user-plus"),
                        attrs: attributes! { class="size-4" }
                    )
                    "Add user"
                )
            </div>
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
                                let remove_id = row.user_id.clone();
                                let remove_name = name.clone();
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
                                                    "No username"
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
                                                dropdown_menu_separator()
                                                dropdown_menu_item(
                                                    close: Some(&menu),
                                                    attrs: attributes! {
                                                        class="text-destructive hover:bg-destructive/10"
                                                        @click=$(|_e: Event| {
                                                            r_id.set(remove_id.clone());
                                                            r_name.set(remove_name.clone());
                                                            r_open.set(true);
                                                        })
                                                    },
                                                    icon(data: iconify_icon!("lucide:user-minus"))
                                                    "Remove from list"
                                                )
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

    // ---------------- Remove ----------------
    alert_dialog(
        open: $(r_open.get()),
        attrs: attributes! {
            id="user-remove-dialog"
            aria-labelledby="user-remove-title"
            aria-describedby="user-remove-description"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !removing.get() {
                    r_open.set(false);
                }
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-md" },
            dialog_header(
                <div class="flex items-start gap-3">
                    <span
                        class="inline-flex size-9 shrink-0 items-center justify-center rounded-xl bg-destructive/10 text-destructive"
                    >
                        icon(
                            data: iconify_icon!("lucide:user-minus"),
                            attrs: attributes! { class="size-4" }
                        )
                    </span>
                    <div class="flex flex-col gap-1.5">
                        dialog_title(
                            attrs: attributes! { id="user-remove-title" },
                            "Remove from the list?"
                        )
                        dialog_description(
                            attrs: attributes! { id="user-remove-description" },
                            <span class="font-medium text-foreground">
                                $(r_name.get())
                            </span>
                            " loses access and leaves this list. Records they added stay. You can add them again later."
                        )
                    </div>
                </div>
            )
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(removing.get())
                        @click=$(|_e: Event| r_open.set(false))
                    },
                    "Cancel"
                )
                button(
                    variant: ButtonVariant::Destructive,
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(removing.get())
                        @click=$(async |_e: Event| {
                            removing.set(true);
                            let result = remove_user_access(r_id.get()).await;
                            removing.set(false);
                            r_open.set(false);
                            if result.is_ok() {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "User removed".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                refresh.increment();
                            } else {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "error".to_owned(),
                                        title: "Could not remove".to_owned(),
                                        description: result.unwrap_err(),
                                    },
                                );
                            }
                        })
                    },
                    <span class="contents" :hidden=$(!removing.get())>
                        icon(
                            data: iconify_icon!("lucide:loader-circle"),
                            attrs: attributes! { class="size-4 animate-spin" }
                        )
                    </span>
                    "Remove"
                )
            )
        )
    )

    // ---------------- Add: search ----------------
    dialog(
        open: $(add_open.get()),
        attrs: attributes! {
            id="user-add-dialog"
            aria-labelledby="user-add-title"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !pick_open.get() {
                    add_open.set(false);
                }
            })
            @click=$(|e: Event| if e.target.id == "user-add-dialog" {
                add_open.set(false);
            })
        },
        dialog_content(
            attrs: attributes! { class="sm:max-w-lg" },
            dialog_header(
                dialog_title(attrs: attributes! { id="user-add-title" }, "Add a user")
                dialog_description(
                    "Search everyone who has signed in to the auth server. Admins and people already listed aren't shown."
                )
            )
            <div class="relative">
                icon(
                    data: iconify_icon!("lucide:search"),
                    attrs: attributes! {
                        class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground"
                    }
                )
                input(
                    attrs: attributes! {
                        type="search"
                        class="pl-9"
                        placeholder="Name, email or username"
                        aria-label="Search users"
                        autocomplete="off"
                        autocapitalize="none"
                        :value=$(query.get())
                        @input=$(|e: Event| {
                            query.set(e.target.value);
                            page.set(1);
                        })
                    }
                )
            </div>
            user_search(
                active: add_open.clone(),
                query: query.clone(),
                page: page.clone(),
                pick: pick.clone(),
                pick_role: pick_role.clone(),
                pick_open: pick_open.clone()
            )
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! { type="button" @click=$(|_e: Event| add_open.set(false)) },
                    "Close"
                )
            )
        )
    )

    // ---------------- Add: confirm ----------------
    alert_dialog(
        open: $(pick_open.get()),
        attrs: attributes! {
            id="user-add-confirm-dialog"
            aria-labelledby="user-add-confirm-title"
            aria-describedby="user-add-confirm-description"
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !adding.get() {
                    pick_open.set(false);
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
                            data: iconify_icon!("lucide:user-plus"),
                            attrs: attributes! { class="size-4" }
                        )
                    </span>
                    <div class="flex min-w-0 flex-col gap-1.5">
                        dialog_title(
                            attrs: attributes! { id="user-add-confirm-title" },
                            "Give access?"
                        )
                        dialog_description(
                            attrs: attributes! { id="user-add-confirm-description" },
                            <span class="font-medium text-foreground">
                                $(pick.get().name)
                            </span>
                            <span class="block truncate">$(pick.get().email)</span>
                        )
                    </div>
                </div>
            )
            <div class="flex flex-col gap-2">
                <p class="text-sm font-medium">"Access"</p>
                <div
                    class="inline-flex w-fit items-center gap-1 rounded-lg border bg-muted/60 p-1"
                    role="group"
                    aria-label="Access level"
                >
                    for role in GRANTABLE {
                        let role_s = role.to_owned();
                        <button
                            type="button"
                            class=(ROLE_BUTTON)
                            :aria-pressed=$(if pick_role.get() == role {
                                "true"
                            } else {
                                "false"
                            })
                            @click=$(|_e: Event| pick_role.set(role_s.clone()))
                        >
                            (role_label(role))
                        </button>
                    }
                </div>
                <p class="text-xs text-muted-foreground">
                    <span :hidden=$(pick_role.get() != "adder")>
                        "Can view and add rent; additions wait for an admin's approval."
                    </span>
                    <span :hidden=$(pick_role.get() != "viewer")>
                        "Can only view records."
                    </span>
                </p>
            </div>
            dialog_footer(
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        type="button"
                        :disabled=$(adding.get())
                        @click=$(|_e: Event| pick_open.set(false))
                    },
                    "Back"
                )
                button(
                    attrs: attributes! {
                        type="button"
                        class="gap-2"
                        :disabled=$(adding.get())
                        @click=$(async |_e: Event| {
                            adding.set(true);
                            let result = add_user_access(pick.get().id, pick_role.get()).await;
                            adding.set(false);
                            pick_open.set(false);
                            if result.is_ok() {
                                add_open.set(false);
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "success".to_owned(),
                                        title: "User added".to_owned(),
                                        description: result.unwrap(),
                                    },
                                );
                                refresh.increment();
                            } else {
                                toast.set(
                                    Toast {
                                        seq: toast.get().seq + 1,
                                        kind: "error".to_owned(),
                                        title: "Could not add".to_owned(),
                                        description: result.unwrap_err(),
                                    },
                                );
                            }
                        })
                    },
                    <span class="contents" :hidden=$(!adding.get())>
                        icon(
                            data: iconify_icon!("lucide:loader-circle"),
                            attrs: attributes! { class="size-4 animate-spin" }
                        )
                    </span>
                    "Add"
                )
            )
        )
    )
})
}

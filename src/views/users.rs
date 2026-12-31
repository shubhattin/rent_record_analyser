//! Users page (`/users`, admins only; linked from the account menu): every user with a `user_permissions` row, their access
//! level, and a per-row menu to change it (Adder / Viewer / No access) or remove the
//! row; adders can also be allowed to record rent they kept back (`can_withhold`).
//! "Add user" opens a dialog that searches the auth server's users (admins and
//! users already listed are left out); picking one asks for the access level.
//! Every change goes through a confirmation dialog.
//!
//! The list is a shard: after a change it re-renders through its own `refresh` signal.
//! The search results are a nested shard that re-renders as the query or page changes.

use topcoat::{
  Result,
  context::{Cx, context},
  icon::{icon, iconify::iconify_icon},
  runtime::{Event, Signal, procedure, record, shard, signal},
  view::{View, attributes, component, element_id, view},
};

use crate::components::app_header::app_header;
use crate::components::badge::{BadgeVariant, badge};
use crate::components::button::{ButtonSize, ButtonVariant, button, button_variants};
use crate::components::dialog::{dialog_description, dialog_footer, dialog_title};
use crate::components::dropdown_menu::{
  dropdown_menu, dropdown_menu_content, dropdown_menu_item, dropdown_menu_label,
  dropdown_menu_separator, dropdown_menu_trigger,
};
use crate::components::empty::empty;
use crate::components::floating::FloatingAlign;
use crate::components::form_dialog::{Tone, dialog_frame, form_dialog, submit};
use crate::components::input::input;
use crate::components::segments::segments;
use crate::components::table::{
  table, table_body, table_cell, table_head, table_header, table_row,
};
use crate::components::toast::{Toast, toaster};
use crate::features::audit::Actor;
use crate::features::auth::{
  UserSearch, Viewer, require_admin, search_users, user_names, user_profiles,
};
use crate::features::lang::{date_label, shown};
use crate::features::permissions::{self, GRANTABLE, ROLES};
use crate::state::AppState;
use crate::{msg, t, tr};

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
                    (t!(header_ledger))
                </a>
                <h1 class="text-2xl font-semibold tracking-tight">(t!(users_title))</h1>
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
  let viewer = require_admin(cx).await?;
  let state = context::<AppState>(cx);
  let names = user_names(cx, &[user_id.as_str()]).await;
  let target_name = names.get(&user_id).map(String::as_str);
  let done = permissions::set_role(
    &state.db,
    Actor::from_viewer(viewer),
    &user_id,
    target_name,
    &role,
  )
  .await;
  Ok(shown(cx, done))
}

#[procedure]
async fn set_user_withhold(
  cx: &Cx,
  user_id: String,
  can_withhold: bool,
) -> Result<std::result::Result<String, String>> {
  let viewer = require_admin(cx).await?;
  let state = context::<AppState>(cx);
  let names = user_names(cx, &[user_id.as_str()]).await;
  let target_name = names.get(&user_id).map(String::as_str);
  let done = permissions::set_can_withhold(
    &state.db,
    Actor::from_viewer(viewer),
    &user_id,
    target_name,
    can_withhold,
  )
  .await;
  Ok(shown(cx, done))
}

#[procedure]
async fn add_user_access(
  cx: &Cx,
  user_id: String,
  role: String,
) -> Result<std::result::Result<String, String>> {
  let viewer = require_admin(cx).await?;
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
  let done = match found {
    Ok(page) => match page.users.iter().find(|u| u.id == user_id) {
      Some(user) => {
        permissions::add(
          &state.db,
          Actor::from_viewer(viewer),
          &user_id,
          Some(user.name.as_str()),
          &role,
        )
        .await
      }
      None => Err(msg!(users_err_not_addable)),
    },
    Err(e) => Err(e),
  };
  Ok(shown(cx, done))
}

#[procedure]
async fn remove_user_access(
  cx: &Cx,
  user_id: String,
) -> Result<std::result::Result<String, String>> {
  let viewer = require_admin(cx).await?;
  let state = context::<AppState>(cx);
  let names = user_names(cx, &[user_id.as_str()]).await;
  let target_name = names.get(&user_id).map(String::as_str);
  let done =
    permissions::remove(&state.db, Actor::from_viewer(viewer), &user_id, target_name).await;
  Ok(shown(cx, done))
}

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
          Err(e) => (Default::default(), Some(e.text(cx))),
        }
      }
      Err(e) => (Default::default(), Some(e.text(cx))),
    }
  } else {
    (Default::default(), None)
  };
  let total = found.total as usize;
  let pages = total.div_ceil(SEARCH_PAGE).max(1);
  let first = (current - 1) * SEARCH_PAGE + 1;
  let last = (first + found.users.len()).saturating_sub(1);
  let no_results = if text.is_empty() {
    tr!(cx, users_none_left)
  } else {
    tr!(cx, users_no_match, text: text.as_str())
  };
  let search_failed = tr!(cx, users_search_failed);
  let none_found = tr!(cx, users_none_found);

  Ok(view! {
    <div class="flex flex-col gap-3">
        if !is_active {

        } else if let Some(error) = &error {
            empty(
                icon_data: iconify_icon!("lucide:triangle-alert"),
                title: &search_failed,
                description: Some(error.as_str()),
                attrs: attributes! { class="py-8" }
            )
        } else if found.users.is_empty() {
            empty(
                icon_data: iconify_icon!("lucide:search-x"),
                title: &none_found,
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
                            (t!(common_add))
                        )
                    </li>
                }
            </ul>
            <div class="flex items-center justify-between gap-3">
                <p class="text-xs text-muted-foreground tabular-nums">
                    (t!(users_range, first, last, total))
                </p>
                <div class="flex items-center gap-1">
                    button(
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Icon,
                        attrs: attributes! {
                            type="button"
                            aria-label=(t!(users_previous_page))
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
                            aria-label=(t!(users_next_page))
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
  let error = loaded.err().map(|e| e.text(cx));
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

  // Withholding confirmation (`w_allow`: allow or revoke).
  let w_open = signal(cx, || false);
  let w_saving = signal(cx, || false);
  let w_id = signal(cx, String::new);
  let w_name = signal(cx, String::new);
  let w_allow = signal(cx, || false);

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
  let grantable = GRANTABLE.map(|role| (role, tr!(cx, access_role, role)));
  let load_failed = tr!(cx, users_load_failed);
  let no_users = tr!(cx, users_empty);
  let no_users_hint = tr!(cx, users_empty_hint);
  let access_label = tr!(cx, users_access_level);
  let back = tr!(cx, common_back);
  let confirm_text = tr!(cx, common_confirm);
  let changed = tr!(cx, users_changed);
  let change_failed = tr!(cx, users_change_failed);
  let withhold_changed = tr!(cx, users_withhold_changed);
  let withhold_failed = tr!(cx, users_withhold_failed);
  let remove_text = tr!(cx, common_remove);
  let removed = tr!(cx, users_removed);
  let remove_failed = tr!(cx, users_remove_failed);
  let add_text = tr!(cx, common_add);
  let added = tr!(cx, users_added);
  let add_failed = tr!(cx, users_add_failed);

  Ok(view! {
    <div class="flex flex-col gap-4">
        <div class="flex flex-wrap items-center justify-between gap-3">
            <p class="text-sm text-muted-foreground">(t!(users_intro))</p>
            <div class="flex items-center gap-3">
                <p class="text-xs text-muted-foreground">
                    (t!(users_with_access, count: with_access, total: rows.len()))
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
                    (t!(users_add))
                )
            </div>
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
                    icon_data: iconify_icon!("lucide:users"),
                    title: &no_users,
                    description: Some(no_users_hint.as_str())
                )
            } else {
                <div class="overflow-x-auto">
                    table(
                        table_header(
                            attrs: attributes! { class="bg-muted/40" },
                            table_row(
                                table_head((t!(users_user)))
                                table_head((t!(header_access)))
                                table_head(
                                    attrs: attributes! { class="max-sm:hidden" },
                                    (t!(users_since))
                                )
                                table_head(
                                    attrs: attributes! { class="w-12" },
                                    <span class="sr-only">(t!(records_actions))</span>
                                )
                            )
                        )
                        table_body(
                            #[key(row.user_id.clone())]
                            for row in &rows {
                                let profile = profiles.get(&row.user_id);
                                let name = profile.map_or_else(
                                    || tr!(cx, users_unknown),
                                    |p| p.name.clone(),
                                );
                                let username = profile.and_then(|p| p.username.clone());
                                let since = date_label(cx, row.created_at.date_naive());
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
                                                    (t!(users_no_username))
                                                }
                                            </span>
                                        </div>
                                    )
                                    table_cell(
                                        match current.as_str() {
                                            "adder" => {
                                                <div class="flex flex-wrap items-center gap-1.5">
                                                    badge(
                                                        variant: BadgeVariant::Outline,
                                                        attrs: attributes! {
                                                            class="gap-1 border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
                                                        },
                                                        icon(
                                                            data: iconify_icon!("lucide:circle-plus"),
                                                            attrs: attributes! { class="size-3" }
                                                        )
                                                        (t!(access_role, role: "adder"))
                                                    )
                                                    if row.can_withhold {
                                                        badge(
                                                            variant: BadgeVariant::Outline,
                                                            attrs: attributes! {
                                                                class="gap-1 border-amber-500/30 bg-amber-500/10 text-amber-800 dark:text-amber-300"
                                                            },
                                                            icon(
                                                                data: iconify_icon!("lucide:hand-coins"),
                                                                attrs: attributes! { class="size-3" }
                                                            )
                                                            (t!(users_can_withhold))
                                                        )
                                                    }
                                                </div>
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
                                                    (t!(access_role, role: "viewer"))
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
                                                    (t!(access_role, role: "none"))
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
                                                    aria-label=(t!(users_row_actions))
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
                                                dropdown_menu_label((t!(users_set_access)))
                                                for role in ROLES {
                                                    let is_current = role == current;
                                                    let user_id = row.user_id.clone();
                                                    let name = name.clone();
                                                    let role_s = role.to_owned();
                                                    let label = tr!(cx, access_role, role);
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
                                                        (t!(access_role, role))
                                                        if is_current {
                                                            <span class="ml-auto pl-4 text-muted-foreground">
                                                                "✓"
                                                            </span>
                                                        }
                                                    )
                                                }
                                                if current == "adder" {
                                                    let withhold_id = row.user_id.clone();
                                                    let withhold_name = name.clone();
                                                    let allow = !row.can_withhold;
                                                    dropdown_menu_separator()
                                                    dropdown_menu_item(
                                                        close: Some(&menu),
                                                        attrs: attributes! {
                                                            class=(if row.can_withhold {
                                                                "text-amber-800 dark:text-amber-300"
                                                            } else {
                                                                ""
                                                            })
                                                            @click=$(|_e: Event| {
                                                                w_id.set(withhold_id.clone());
                                                                w_name.set(withhold_name.clone());
                                                                w_allow.set(allow);
                                                                w_open.set(true);
                                                            })
                                                        },
                                                        if row.can_withhold {
                                                            icon(data: iconify_icon!("lucide:ban"))
                                                            (t!(users_withhold_off))
                                                        } else {
                                                            icon(data: iconify_icon!("lucide:hand-coins"))
                                                            (t!(users_withhold_on))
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
                                                    (t!(users_remove))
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

    // ---------------- Change access ----------------
    // Borrowed: the nested `view!`s would move them.
    let (c_name, c_label, r_name, pick) = (&c_name, &c_label, &r_name, &pick);
    let (w_name, w_allow) = (&w_name, &w_allow);
    form_dialog(
        id: "user-access-dialog",
        open: &open,
        saving: &saving,
        alert: true,
        badge: Some(iconify_icon!("lucide:user-cog")),
        title: view! { (t!(users_change_title)) },
        description: view! {
            (t!(users_change_text.before))
            <span class="font-medium text-foreground">$(c_name.get())</span>
            (t!(users_change_text.middle))
            <span class="font-medium text-foreground">$(c_label.get())</span>
            (t!(users_change_text.after))
        },
        submit_text: &confirm_text,
        submit: attributes! {
            @click=(submit!(
                        (open, saving, toast, refresh)
                        set_user_access(c_id.get(), c_role.get());
                        ok changed;
                        failed change_failed
                    ))
        }
    )

    // ---------------- Withholding ----------------
    form_dialog(
        id: "user-withhold-dialog",
        open: &w_open,
        saving: &w_saving,
        alert: true,
        badge: Some(iconify_icon!("lucide:hand-coins")),
        title: view! {
            <span :hidden=$(!w_allow.get())>(t!(users_withhold_on.title))</span>
            <span :hidden=$(w_allow.get())>(t!(users_withhold_off.title))</span>
        },
        description: view! {
            <span :hidden=$(!w_allow.get())>
                <span class="font-medium text-foreground">$(w_name.get())</span>
                (t!(users_withhold_on.text))
            </span>
            <span :hidden=$(w_allow.get())>
                <span class="font-medium text-foreground">$(w_name.get())</span>
                (t!(users_withhold_off.text))
            </span>
            (t!(users_withhold_when))
        },
        submit_text: &confirm_text,
        submit: attributes! {
            @click=(submit!(
                        (w_open, w_saving, toast, refresh)
                        set_user_withhold(w_id.get(), w_allow.get());
                        ok withhold_changed;
                        failed withhold_failed
                    ))
        }
    )

    // ---------------- Remove ----------------
    form_dialog(
        id: "user-remove-dialog",
        open: &r_open,
        saving: &removing,
        alert: true,
        tone: Tone::Danger,
        badge: Some(iconify_icon!("lucide:user-minus")),
        title: view! { (t!(users_remove.title)) },
        description: view! {
            <span class="font-medium text-foreground">$(r_name.get())</span>
            (t!(users_remove.text))
        },
        submit_text: &remove_text,
        submit: attributes! {
            @click=(submit!(
                        (r_open, removing, toast, refresh)
                        remove_user_access(r_id.get());
                        ok removed;
                        failed remove_failed
                    ))
        }
    )

    // ---------------- Add: search ----------------
    dialog_frame(
        id: "user-add-dialog",
        open: &add_open,
        // Escape closes the confirmation above it first.
        locked: &pick_open,
        wide: true,
        header: view! {
            dialog_title(
                attrs: attributes! { id="user-add-dialog-title" },
                (t!(users_add.title))
            )
            dialog_description((t!(users_add.text)))
        },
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
                    placeholder=(t!(users_search.placeholder))
                    aria-label=(t!(users_search))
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
                (t!(common_close))
            )
        )
    )

    // ---------------- Add: confirm ----------------
    form_dialog(
        id: "user-add-confirm-dialog",
        open: &pick_open,
        saving: &adding,
        alert: true,
        badge: Some(iconify_icon!("lucide:user-plus")),
        title: view! { (t!(users_give_title)) },
        description: view! {
            <span class="font-medium text-foreground">$(pick.get().name)</span>
            <span class="block truncate">$(pick.get().email)</span>
        },
        cancel_text: Some(&back),
        submit_text: &add_text,
        submit: attributes! {
            @click=(submit!(
                        (pick_open, adding, toast, refresh)
                        add_user_access(pick.get().id, pick_role.get());
                        ok added;
                        failed add_failed;
                        then { add_open.set(false); }
                    ))
        },
        <div class="flex flex-col gap-2">
            <p class="text-sm font-medium">(t!(header_access))</p>
            segments(label: &access_label, options: &grantable, value: &pick_role)
            <p class="text-xs text-muted-foreground">
                <span :hidden=$(pick_role.get() != "adder")>
                    (t!(users_role_hint, role: "adder"))
                </span>
                <span :hidden=$(pick_role.get() != "viewer")>
                    (t!(users_role_hint, role: "viewer"))
                </span>
            </p>
        </div>
    )
})
}

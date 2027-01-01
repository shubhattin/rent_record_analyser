//! Account popover of the top bar: who is signed in, their name and photo (change the
//! name, copy either from Google), the link to their account page on the auth server,
//! the admin pages and sign-out.
//!
//! Profiles live on the auth server ([`crate::features::auth`]). After a change the
//! page reruns (a signal the server reads, as in
//! [`lang_menu`](super::app_header::lang_menu)), so the new name and photo show up in
//! place and the popover stays open.

use topcoat::{
  Result,
  context::Cx,
  icon::{IconData, icon, iconify::iconify_icon},
  router::href,
  runtime::{Event, Signal, procedure, record, signal},
  view::{Child, View, attributes, component, element_id, view},
};

use super::app_header::initials;
use super::auth_screens::google_icon;
use super::badge::{BadgeVariant, badge};
use super::button::{ButtonSize, ButtonVariant, button, button_variants};
use super::floating::FloatingAlign;
use super::form_dialog::busy_icon;
use super::input::input;
use super::popover::{popover, popover_content, popover_trigger};
use super::separator::separator;
use crate::features::auth::{
  NAME_MAX, SyncError, User, Viewer, account_page_url, rename, require_access, sync_google,
};
use crate::t;

/// The outcome of a profile change, shown under the buttons.
#[record]
#[derive(Clone, Debug, Default)]
pub struct Outcome {
  /// `""` (nothing yet), `"done"`, `"error"` or `"sign_in"` (Google must be asked again).
  pub kind: String,
  pub text: String,
}

fn outcome(kind: &str, text: String) -> Outcome {
  Outcome {
    kind: kind.to_owned(),
    text,
  }
}

#[procedure]
async fn rename_proc(cx: &Cx, name: String) -> Result<Outcome> {
  require_access(cx).await?;
  Ok(match rename(cx, &name).await {
    Ok(done) => outcome("done", done.text(cx)),
    Err(error) => outcome("error", error.text(cx)),
  })
}

/// `field`: `name` or `image`.
#[procedure]
async fn sync_google_proc(cx: &Cx, field: String) -> Result<Outcome> {
  require_access(cx).await?;
  Ok(match sync_google(cx, &field).await {
    Ok(done) => outcome("done", done.text(cx)),
    Err(SyncError::SignInAgain) => outcome(
      "sign_in",
      t!(account_err_sign_in_again).resolve(cx).into_owned(),
    ),
    Err(SyncError::Other(error)) => outcome("error", error.text(cx)),
  })
}

/// The user's photo over their initials (which stay if it does not load). The
/// parent is `relative` and round.
#[component]
async fn photo(cx: &Cx, user: &User) -> Result<impl View> {
  let initials = initials(&user.name);
  Ok(view! {
    (initials)
    if let Some(src) = user.photo() {
        // Google refuses photo requests that name another site as the referrer.
        <img
            src=(src)
            alt=""
            referrerpolicy="no-referrer"
            class="absolute inset-0 size-full rounded-full object-cover"
            onerror="this.remove()"
        >
    }
})
}

/// One "Copy from Google" button.
#[component]
async fn sync_button(
  cx: &Cx,
  field: &str,
  glyph: IconData,
  /// This button's own spinner.
  pending: &Signal<bool>,
  /// Any change running.
  busy: &Signal<bool>,
  result: &Signal<Outcome>,
  /// The name editor, closed by a success (its text may be out of date).
  editing: &Signal<bool>,
  changes: &Signal<usize>,
  #[default] child: Child<'_>,
) -> Result<impl View> {
  let field = field.to_owned();
  Ok(view! {
    button(
        variant: ButtonVariant::Outline,
        size: ButtonSize::Sm,
        attrs: attributes! {
            type="button"
            class="flex-1 gap-1.5"
            :disabled=$(busy.get())
            @click=$(async |_e: Event| {
                busy.set(true);
                pending.set(true);
                let done = sync_google_proc(field.clone()).await;
                result.set(done);
                pending.set(false);
                busy.set(false);
                if result.get().kind == "done" {
                    editing.set(false);
                    changes.increment();
                }
            })
        },
        busy_icon(busy: pending, glyph: Some(glyph))
        (child)
    )
})
}

#[component]
pub async fn account_menu(cx: &Cx, viewer: &Viewer) -> Result<impl View> {
  let user = &viewer.user;
  let menu = element_id(cx);
  let name_field = element_id(cx);
  let account_page = account_page_url(cx);
  let current_name = user.name.clone();

  let editing = signal(cx, || false);
  let name = signal(cx, || user.name.clone());
  let busy = signal(cx, || false);
  let saving = signal(cx, || false);
  let photo_pending = signal(cx, || false);
  let name_pending = signal(cx, || false);
  let result = signal(cx, Outcome::default);
  let changes = signal(cx, || 0usize);
  // The tracked read that turns a change into a page rerun.
  let _rerun = changes.get();

  Ok(view! {
    popover(
        popover_trigger(
            target: &menu,
            attrs: attributes! {
                aria-label=(t!(header_account))
                class="relative ml-1 inline-flex size-9 cursor-pointer items-center justify-center rounded-full bg-secondary text-xs font-semibold text-secondary-foreground ring-offset-background transition-shadow outline-none hover:ring-2 hover:ring-ring/30 focus-visible:ring-[3px] focus-visible:ring-ring/50"
            },
            photo(user: user)
        )
        popover_content(
            id: &menu,
            align: FloatingAlign::End,
            attrs: attributes! { class="w-80 max-w-[calc(100vw-1rem)] p-0!" },
            <div class="flex flex-col">
                <div class="flex items-center gap-3 p-4">
                    <span
                        class="brand-gradient relative inline-flex size-12 shrink-0 items-center justify-center rounded-full text-sm font-semibold text-primary-foreground"
                    >
                        photo(user: user)
                    </span>
                    <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                        <p class="truncate leading-tight font-medium">(&user.name)</p>
                        <p class="truncate text-xs text-muted-foreground">
                            (&user.email)
                        </p>
                    </div>
                    button(
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Icon,
                        attrs: attributes! {
                            type="button"
                            class="size-8 shrink-0"
                            aria-label=(t!(account_edit_name))
                            title=(t!(account_edit_name))
                            :aria-expanded=$(if editing.get() {
                                "true"
                            } else {
                                "false"
                            })
                            @click=$(|_e: Event| {
                                name.set(current_name.clone());
                                result.set(
                                    Outcome { kind: "".to_owned(), text: "".to_owned() },
                                );
                                editing.set(!editing.get());
                            })
                        },
                        icon(
                            data: iconify_icon!("lucide:pencil"),
                            attrs: attributes! { class="size-4" }
                        )
                    )
                </div>
                <div class="flex flex-col gap-3 px-4 pb-4">
                    <form
                        class="flex gap-2"
                        :hidden=$(!editing.get())
                        @submit=$(async |e: Event| {
                            e.prevent_default();
                            busy.set(true);
                            saving.set(true);
                            let done = rename_proc(name.get()).await;
                            result.set(done);
                            saving.set(false);
                            busy.set(false);
                            if result.get().kind == "done" {
                                editing.set(false);
                                changes.increment();
                            }
                        })
                    >
                        <label for=(&name_field) class="sr-only">
                            (t!(account_name))
                        </label>
                        input(
                            attrs: attributes! {
                                id=(&name_field)
                                type="text"
                                class="h-8!"
                                maxlength=(NAME_MAX)
                                autocomplete="name"
                                :value=$(name.get())
                                @input=$(|e: Event| name.set(e.target.value))
                            }
                        )
                        button(
                            size: ButtonSize::Sm,
                            attrs: attributes! { type="submit" class="gap-1.5" :disabled=$(busy.get()) },
                            busy_icon(busy: &saving, glyph: None)
                            (t!(common_save))
                        )
                    </form>
                    <div class="flex flex-col gap-1.5">
                        <p
                            class="flex items-center gap-1.5 text-xs text-muted-foreground [&_svg]:size-3"
                        >
                            google_icon()
                            (t!(account_from_google))
                        </p>
                        <div class="flex gap-2">
                            sync_button(
                                field: "image",
                                glyph: iconify_icon!("lucide:image"),
                                pending: &photo_pending,
                                busy: &busy,
                                result: &result,
                                editing: &editing,
                                changes: &changes,
                                (t!(account_photo))
                            )
                            sync_button(
                                field: "name",
                                glyph: iconify_icon!("lucide:user-round"),
                                pending: &name_pending,
                                busy: &busy,
                                result: &result,
                                editing: &editing,
                                changes: &changes,
                                (t!(account_name))
                            )
                        </div>
                    </div>
                    <div
                        class="flex flex-col gap-2 text-xs"
                        role="status"
                        :hidden=$(result.get().kind == "")
                    >
                        <p
                            :class=$(if result.get().kind == "done" {
                                "text-muted-foreground"
                            } else {
                                "text-destructive"
                            })
                        >
                            $(result.get().text)
                        </p>
                        <a
                            href="/api/auth/google?consent=1"
                            class=(topcoat::view::class!(
                                button_variants(ButtonVariant::Outline, ButtonSize::Sm),
                                "w-full gap-2",
                            ))
                            :hidden=$(result.get().kind != "sign_in")
                        >
                            google_icon()
                            (t!(account_sign_in_again))
                        </a>
                    </div>
                </div>
                separator()
                <div class="flex items-center justify-between px-4 py-3 text-sm">
                    <span class="text-muted-foreground">(t!(header_access))</span>
                    badge(variant: BadgeVariant::Secondary, (viewer.access.label()))
                </div>
                separator()
                <div class="flex flex-col gap-0.5 p-2 pb-0">
                    menu_link(
                        href: &account_page,
                        glyph: iconify_icon!("lucide:circle-user-round"),
                        external: true,
                        (t!(account_page))
                    )
                    if viewer.access.is_admin() {
                        menu_link(
                            href: "/users",
                            glyph: iconify_icon!("lucide:users"),
                            (t!(header_manage_users))
                        )
                        menu_link(
                            href: "/audit",
                            glyph: iconify_icon!("lucide:scroll-text"),
                            (t!(header_audit_logs))
                        )
                    }
                </div>
                <form
                    method="post"
                    action=(href!(crate::features::auth::sign_out))
                    class="p-2 pt-0.5"
                >
                    button(
                        variant: ButtonVariant::Ghost,
                        attrs: attributes! { type="submit" class="w-full justify-start gap-2" },
                        icon(
                            data: iconify_icon!("lucide:log-out"),
                            attrs: attributes! { class="size-4" }
                        )
                        (t!(header_sign_out))
                    )
                </form>
            </div>
        )
    )
})
}

#[component]
async fn menu_link(
  cx: &Cx,
  href: &str,
  glyph: IconData,
  /// Leaves this site.
  #[default]
  external: bool,
  #[default] child: Child<'_>,
) -> Result<impl View> {
  Ok(view! {
    <a
        href=(href)
        class=(topcoat::view::class!(
            button_variants(ButtonVariant::Ghost, ButtonSize::Md),
            "w-full justify-start gap-2",
        ))
    >
        icon(data: glyph, attrs: attributes! { class="size-4" })
        (child)
        if external {
            icon(
                data: iconify_icon!("lucide:arrow-up-right"),
                attrs: attributes! { class="ml-auto size-3.5 text-muted-foreground" }
            )
        }
    </a>
})
}

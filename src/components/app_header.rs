//! Sticky top bar: brand, Ledger / Rooms links, theme menu, account popover (admins
//! also get "Manage users" and "Audit logs").
//!
//! Theme changes and sign-out are plain form POSTs (no client code).

use topcoat::{
  Result,
  context::Cx,
  icon::{icon, iconify::iconify_icon},
  router::{href, request::original_uri},
  view::{View, attributes, component, element_id, view},
};

use super::auth_screens::brand_mark;
use super::badge::{BadgeVariant, badge};
use super::button::{ButtonSize, ButtonVariant, button, button_variants};
use super::dropdown_menu::{dropdown_menu, dropdown_menu_content, dropdown_menu_trigger};
use super::floating::FloatingAlign;
use super::popover::{popover, popover_content, popover_trigger};
use super::separator::separator;
use crate::features::auth::Viewer;
use crate::features::theme::{Theme, theme};

const MENU_ITEM: &str = "flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-sm \
  whitespace-nowrap outline-none hover:bg-foreground/5 focus-visible:bg-foreground/5 \
  active:bg-foreground/10 disabled:pointer-events-none disabled:opacity-50 \
  [&_svg]:size-4 [&_svg]:shrink-0";

/// Initials for an avatar (`Shubham Anand` → `SA`).
pub fn initials(name: &str) -> String {
  let letters: String = name
    .split_whitespace()
    .filter_map(|w| w.chars().next())
    .take(2)
    .collect();
  if letters.is_empty() {
    "?".to_owned()
  } else {
    letters.to_uppercase()
  }
}

/// Light / dark / system switcher (form POST to `/api/theme`).
#[component]
pub async fn theme_menu(cx: &Cx) -> Result<impl View> {
  let current = theme(cx);
  let uri = original_uri(cx);
  let return_to = uri
    .path_and_query()
    .map_or_else(|| "/".to_owned(), ToString::to_string);
  let theme_menu = element_id(cx);

  Ok(view! {
    dropdown_menu(
        dropdown_menu_trigger(
            target: &theme_menu,
            attrs: attributes! {
                aria-label="Toggle theme"
                class=(button_variants(ButtonVariant::Ghost, ButtonSize::Icon))
            },
            match current {
                Theme::Dark => {
                    icon(
                        data: iconify_icon!("lucide:moon"),
                        attrs: attributes! { class="size-4" }
                    )
                }
                Theme::Light => {
                    icon(
                        data: iconify_icon!("lucide:sun"),
                        attrs: attributes! { class="size-4" }
                    )
                }
                Theme::System => {
                    icon(
                        data: iconify_icon!("lucide:monitor"),
                        attrs: attributes! { class="size-4" }
                    )
                }
            }
        )
        dropdown_menu_content(
            id: &theme_menu,
            align: FloatingAlign::End,
            <form method="post" action=(href!(crate::features::theme::set_theme))>
                <input type="hidden" name="return_to" value=(&return_to)>
                for option in [Theme::Light, Theme::Dark, Theme::System] {
                    <button
                        type="submit"
                        name="theme"
                        value=(option.slug())
                        class=(MENU_ITEM)
                        aria-pressed=(if option == current { "true" } else { "false" })
                    >
                        match option {
                            Theme::System => {
                                icon(data: iconify_icon!("lucide:monitor"))
                            }
                            Theme::Light => {
                                icon(data: iconify_icon!("lucide:sun"))
                            }
                            Theme::Dark => {
                                icon(data: iconify_icon!("lucide:moon"))
                            }
                        }
                        (option.label())
                        if option == current {
                            <span class="ml-auto pl-4 text-muted-foreground">
                                "✓"
                            </span>
                        }
                    </button>
                }
            </form>
        )
    )
})
}

#[component]
pub async fn app_header(
  cx: &Cx,
  viewer: &Viewer,
  /// Match the wider `max-w-6xl` pages (`/rooms`).
  #[default]
  wide: bool,
) -> Result<impl View> {
  let account_menu = element_id(cx);
  let path = original_uri(cx).path().to_owned();
  let nav_link = |href: &str| {
    if path == href {
      "inline-flex h-9 items-center gap-1.5 rounded-lg bg-muted px-2 text-sm font-medium text-foreground sm:gap-2 sm:px-2.5"
    } else {
      "inline-flex h-9 items-center gap-1.5 rounded-lg px-2 text-sm font-medium text-muted-foreground transition-colors hover:bg-muted/60 hover:text-foreground sm:gap-2 sm:px-2.5"
    }
  };
  let ledger_class = nav_link("/");
  let rooms_class = nav_link("/rooms");
  let user = &viewer.user;
  let initials = initials(&user.name);

  Ok(view! {
    <header
        class="sticky top-0 z-40 w-full border-b border-border/70 bg-background/80 backdrop-blur supports-[backdrop-filter]:bg-background/60"
    >
        <div
            class=(if wide {
                "mx-auto flex h-14 max-w-6xl items-center gap-2 px-4 sm:gap-3"
            } else {
                "mx-auto flex h-14 max-w-5xl items-center gap-2 px-4 sm:gap-3"
            })
        >
            <a
                href="/"
                class="flex items-center gap-2 font-semibold tracking-tight sm:gap-2.5"
                aria-label="Rent Record"
            >
                brand_mark()
                // Two short lines on phones, so the labelled links fit beside it.
                <span
                    class="max-[479px]:w-min max-[479px]:text-xs max-[479px]:leading-tight max-[389px]:hidden"
                >
                    "Rent Record"
                </span>
            </a>

            <div class="flex-1"></div>

            <nav class="flex items-center gap-1">
                <a href="/" class=(ledger_class) aria-label="Ledger" title="Ledger">
                    icon(
                        data: iconify_icon!("lucide:receipt-indian-rupee"),
                        attrs: attributes! { class="size-4" }
                    )
                    <span>"Ledger"</span>
                </a>
                <a href="/rooms" class=(rooms_class) aria-label="Rooms" title="Rooms">
                    icon(
                        data: iconify_icon!("lucide:house"),
                        attrs: attributes! { class="size-4" }
                    )
                    <span>"Rooms"</span>
                </a>
                theme_menu()
                popover(
                    popover_trigger(
                        target: &account_menu,
                        attrs: attributes! {
                            aria-label="Account menu"
                            class="ml-1 inline-flex size-9 cursor-pointer items-center justify-center rounded-full bg-secondary text-xs font-semibold text-secondary-foreground ring-offset-background transition-shadow outline-none hover:ring-2 hover:ring-ring/30 focus-visible:ring-[3px] focus-visible:ring-ring/50"
                        },
                        (&initials)
                    )
                    popover_content(
                        id: &account_menu,
                        align: FloatingAlign::End,
                        attrs: attributes! { class="w-72 p-0" },
                        <div class="flex flex-col">
                            <div class="flex items-center gap-3 p-4">
                                <span
                                    class="brand-gradient inline-flex size-10 shrink-0 items-center justify-center rounded-full text-sm font-semibold text-primary-foreground"
                                >
                                    (&initials)
                                </span>
                                <div class="flex min-w-0 flex-col gap-0.5">
                                    <p class="truncate leading-tight font-medium">
                                        (&user.name)
                                    </p>
                                    <p class="truncate text-xs text-muted-foreground">
                                        (&user.email)
                                    </p>
                                </div>
                            </div>
                            separator()
                            <div
                                class="flex items-center justify-between px-4 py-3 text-sm"
                            >
                                <span class="text-muted-foreground">"Access"</span>
                                badge(
                                    variant: BadgeVariant::Secondary,
                                    (viewer.access.label())
                                )
                            </div>
                            separator()
                            if viewer.access.is_admin() {
                                <div class="flex flex-col gap-0.5 p-2 pb-0">
                                    <a
                                        href="/users"
                                        class=(topcoat::view::class!(
                                            button_variants(ButtonVariant::Ghost, ButtonSize::Md),
                                            "w-full justify-start gap-2",
                                        ))
                                    >
                                        icon(
                                            data: iconify_icon!("lucide:users"),
                                            attrs: attributes! { class="size-4" }
                                        )
                                        "Manage users"
                                    </a>
                                    <a
                                        href="/audit"
                                        class=(topcoat::view::class!(
                                            button_variants(ButtonVariant::Ghost, ButtonSize::Md),
                                            "w-full justify-start gap-2",
                                        ))
                                    >
                                        icon(
                                            data: iconify_icon!("lucide:scroll-text"),
                                            attrs: attributes! { class="size-4" }
                                        )
                                        "Audit logs"
                                    </a>
                                </div>
                            }
                            <form
                                method="post"
                                action=(href!(crate::features::auth::sign_out))
                                class="p-2"
                            >
                                button(
                                    variant: ButtonVariant::Ghost,
                                    attrs: attributes! { type="submit" class="w-full justify-start gap-2" },
                                    icon(
                                        data: iconify_icon!("lucide:log-out"),
                                        attrs: attributes! { class="size-4" }
                                    )
                                    "Sign out"
                                )
                            </form>
                        </div>
                    )
                )
            </nav>
        </div>
    </header>
})
}

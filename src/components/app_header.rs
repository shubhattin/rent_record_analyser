//! Sticky top bar: brand, Ledger / Rooms links, language and theme menus, account
//! popover (admins also get "Manage users" and "Audit logs").
//!
//! Theme changes and sign-out are plain form POSTs (no client code). The language
//! menu switches in place: see [`lang_menu`].

use topcoat::{
  Result,
  context::Cx,
  icon::{icon, iconify::iconify_icon},
  router::{href, request::original_uri},
  runtime::{Event, signal},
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
use crate::features::lang::{Lang, lang};
use crate::features::theme::{Theme, theme};
use crate::t;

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
                aria-label=(t!(header_theme))
                title=(t!(header_theme))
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

/// Path data of the language icon's letters (24×24 box): अ (Noto Sans
/// Devanagari 600) at the top left, A (Oxanium 700) at the bottom right,
/// outlined from the fonts so the icon never depends on a loaded font.
const LANG_ICON_DEVA: &str = "M12.62 3.86V11.48H10.91V3.86H9.94V2.46H14.02V3.86ZM6.57 2.32Q7.46 2.32 8.02 2.61Q8.57 2.91 8.83 3.41Q9.08 3.9 9.08 4.52Q9.08 5.61 8.23 6.28Q7.38 6.95 5.63 7.07L5.37 5.76Q6.19 5.66 6.63 5.51Q7.07 5.35 7.25 5.13Q7.43 4.9 7.43 4.58Q7.43 4.17 7.16 3.95Q6.89 3.73 6.4 3.73Q5.94 3.73 5.49 3.86Q5.05 3.99 4.6 4.26L4.12 2.92Q4.65 2.63 5.26 2.47Q5.87 2.32 6.57 2.32ZM9.31 8.31Q9.31 9.44 8.58 10.07Q7.85 10.7 6.64 10.7Q5.71 10.7 4.96 10.31Q4.22 9.93 3.58 9.03Q2.94 8.13 2.33 6.56L3.69 5.92Q4.32 7.61 4.96 8.44Q5.6 9.26 6.45 9.26Q7.02 9.26 7.35 8.97Q7.68 8.68 7.68 8.13Q7.68 7.59 7.3 7.16Q6.91 6.74 6.33 6.4L7.14 6.08L7.99 6.02Q8.21 6.19 8.43 6.41Q8.66 6.63 8.81 6.86L8.95 7.12Q9.12 7.38 9.21 7.68Q9.31 7.98 9.31 8.31ZM9.47 6.37Q10 6.37 10.54 6.26Q11.08 6.16 11.61 5.9L11.67 7.35Q11.22 7.55 10.76 7.64Q10.3 7.72 9.82 7.72Q9.38 7.72 8.93 7.64Q8.48 7.56 8.09 7.45L7.84 6.39L7.98 6.19Q8.31 6.28 8.69 6.33Q9.07 6.37 9.47 6.37Z";
const LANG_ICON_LATN: &str = "M13.17 21.31 15.95 12.37H18.91L21.68 21.31L21.44 21.68H19.81L19.25 19.79H15.6L15.04 21.68H13.42ZM16.13 18.03H18.72L17.53 14.12H17.32Z";

/// English / Hindi switcher (header and auth screens).
///
/// A row writes the `lang` cookie in the browser and sets `chosen`. The server
/// reads `chosen` below (a tracked read), so the change reruns the page: the
/// server renders it again in the new language and the browser updates the body
/// in place, keeping the URL, every signal, scroll and typed text. Only the body
/// is updated, so the script also sets `<html lang>`.
#[component]
pub async fn lang_menu(cx: &Cx) -> Result<impl View> {
  let current = lang(cx);
  let chosen = signal(cx, || current.slug().to_owned());
  // The tracked read that turns a change into a page rerun.
  let _rerun = chosen.get();
  let menu = element_id(cx);
  // The letter of the current language is drawn solid, the other dimmed.
  let (deva_opacity, latn_opacity) = match current {
    Lang::En => ("0.5", "1"),
    Lang::Hi => ("1", "0.5"),
  };

  Ok(view! {
    dropdown_menu(
        dropdown_menu_trigger(
            target: &menu,
            attrs: attributes! {
                aria-label=(t!(header_language))
                title=(t!(header_language))
                class=(button_variants(ButtonVariant::Ghost, ButtonSize::Icon))
            },
            <svg
                viewBox="0 0 24 24"
                class="size-5"
                fill="currentColor"
                aria-hidden="true"
                focusable="false"
            >
                <path d=(LANG_ICON_DEVA) opacity=(deva_opacity)></path>
                <path d=(LANG_ICON_LATN) opacity=(latn_opacity)></path>
            </svg>
        )
        dropdown_menu_content(
            id: &menu,
            align: FloatingAlign::End,
            for option in Lang::ALL {
                let slug = option.slug().to_owned();
                <button
                    type="button"
                    lang=(option.slug())
                    class=(MENU_ITEM)
                    aria-pressed=(if option == current { "true" } else { "false" })
                    @click=$(|_e: Event| {
                        // 365 days: `features::lang::MAX_AGE_DAYS`.
                        let _js = raw!(
                            "(function (v) { document.cookie = 'lang=' + v + '; Path=/; Max-Age=31536000; SameSite=Lax' + (location.protocol === 'https:' ? '; Secure' : ''); document.documentElement.lang = v; document.querySelectorAll('[popover]:popover-open').forEach(function (p) { p.hidePopover(); }); })(${slug}.toString())",
                            (),
                        );
                        chosen.set(slug.clone());
                    })
                >
                    <span
                        class=(if option == Lang::Hi {
                            "inline-flex size-5 items-center justify-center rounded-md border border-border bg-muted font-deva-sans text-[13px] leading-none font-semibold"
                        } else {
                            "inline-flex size-5 items-center justify-center rounded-md border border-border bg-muted text-xs leading-none font-semibold"
                        })
                        aria-hidden="true"
                    >
                        (option.letter())
                    </span>
                    (option.endonym())
                    if option == current {
                        <span class="ml-auto pl-4 text-muted-foreground">"✓"</span>
                    }
                </button>
            }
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
  // Narrow phones: less padding below 380px, icons only below 360px, so the
  // language and theme buttons still fit.
  let nav_link = |href: &str| {
    if path == href {
      "inline-flex h-9 items-center gap-1.5 rounded-lg bg-muted px-2 text-sm font-medium text-foreground max-[379px]:px-1.5 sm:gap-2 sm:px-2.5"
    } else {
      "inline-flex h-9 items-center gap-1.5 rounded-lg px-2 text-sm font-medium text-muted-foreground transition-colors hover:bg-muted/60 hover:text-foreground max-[379px]:px-1.5 sm:gap-2 sm:px-2.5"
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
                // Two short lines on phones, hidden below 420px so the links and
                // the language and theme buttons fit beside the logo.
                <span
                    class="max-[479px]:w-min max-[479px]:text-xs max-[479px]:leading-tight max-[419px]:hidden"
                >
                    "Rent Record"
                </span>
            </a>

            <div class="flex-1"></div>

            <nav class="flex items-center gap-1">
                <a
                    href="/"
                    class=(ledger_class)
                    aria-label=(t!(header_ledger))
                    title=(t!(header_ledger))
                >
                    icon(
                        data: iconify_icon!("lucide:receipt-indian-rupee"),
                        attrs: attributes! { class="size-4" }
                    )
                    <span class="max-[359px]:hidden">(t!(header_ledger))</span>
                </a>
                <a
                    href="/rooms"
                    class=(rooms_class)
                    aria-label=(t!(header_rooms))
                    title=(t!(header_rooms))
                >
                    icon(
                        data: iconify_icon!("lucide:house"),
                        attrs: attributes! { class="size-4" }
                    )
                    <span class="max-[359px]:hidden">(t!(header_rooms))</span>
                </a>
                lang_menu()
                theme_menu()
                popover(
                    popover_trigger(
                        target: &account_menu,
                        attrs: attributes! {
                            aria-label=(t!(header_account))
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
                                <span class="text-muted-foreground">
                                    (t!(header_access))
                                </span>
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
                                        (t!(header_manage_users))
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
                                        (t!(header_audit_logs))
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
                                    (t!(header_sign_out))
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

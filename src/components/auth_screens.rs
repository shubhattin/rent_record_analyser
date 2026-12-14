//! Sign-in and "no access" screens (`/login`).
//!
//! Plain HTML against the shared auth server: the Google button links to
//! `/api/auth/google`, and the email-or-username / password form posts to
//! `/api/auth/sign-in`. Errors come back as `/login?error=<code>`.

use topcoat::{
  Result,
  context::Cx,
  icon::{icon, iconify::iconify_icon},
  router::href,
  runtime::{Event, signal},
  view::{Child, View, attributes, component, view},
};

use super::app_header::theme_menu;
use super::button::{ButtonSize, ButtonVariant, button, button_variants};
use super::input::input;
use super::label::label;
use crate::features::auth::User;

/// Official Google "G" (Lucide ships no brand icons).
#[component]
pub async fn google_icon(cx: &Cx) -> Result<impl View> {
  Ok(view! {
    <svg viewBox="0 0 48 48" class="size-4" aria-hidden="true" focusable="false">
        <path
            fill="#EA4335"
            d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z"
        ></path>
        <path
            fill="#4285F4"
            d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z"
        ></path>
        <path
            fill="#FBBC05"
            d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z"
        ></path>
        <path
            fill="#34A853"
            d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z"
        ></path>
    </svg>
})
}

/// Brand mark: a house in a gradient tile.
#[component]
pub async fn brand_mark(cx: &Cx, #[default] large: bool) -> Result<impl View> {
  let (tile, glyph) = if large {
    ("size-12 rounded-2xl", "size-6")
  } else {
    ("size-8 rounded-lg", "size-4")
  };
  Ok(view! {
    <span
        class=(topcoat::view::class!(
            "brand-gradient inline-flex shrink-0 items-center justify-center text-primary-foreground shadow-md",
            tile,
        ))
    >
        icon(data: iconify_icon!("lucide:house"), attrs: attributes! { class=(glyph) })
    </span>
})
}

/// Full-page frame for the auth screens: a warm brand panel beside the form
/// (stacked on small screens).
#[component]
pub async fn auth_shell(cx: &Cx, #[default] child: Child<'_>) -> Result<impl View> {
  Ok(view! {
    <div
        class="app-backdrop relative grid min-h-svh bg-background lg:grid-cols-[1.1fr_1fr]"
    >
        <aside
            class="brand-gradient relative hidden overflow-hidden p-10 text-primary-foreground lg:flex lg:flex-col"
        >
            <div
                class="pointer-events-none absolute -top-24 -right-24 size-96 rounded-full bg-white/10 blur-3xl"
            ></div>
            <div
                class="pointer-events-none absolute -bottom-32 -left-16 size-[28rem] rounded-full bg-black/10 blur-3xl"
            ></div>
            <div
                class="relative flex items-center gap-3 text-lg font-semibold tracking-tight"
            >
                <span
                    class="inline-flex size-10 items-center justify-center rounded-xl bg-white/15 ring-1 ring-white/25 backdrop-blur"
                >
                    icon(
                        data: iconify_icon!("lucide:house"),
                        attrs: attributes! { class="size-5" }
                    )
                </span>
                "Rent Record"
            </div>
            <div class="relative mt-auto flex max-w-md flex-col gap-6">
                <h2 class="text-4xl leading-tight font-semibold tracking-tight">
                    "Every payment, month by month."
                </h2>
                <p class="text-base/relaxed opacity-85">
                    "Rent and electricity in one ledger: monthly totals, a full record table and trends over time."
                </p>
                <ul class="flex flex-col gap-3 text-sm opacity-90">
                    <li class="flex items-center gap-3">
                        icon(
                            data: iconify_icon!("lucide:calendar-range"),
                            attrs: attributes! { class="size-4" }
                        )
                        "Month-wise totals with every payment date"
                    </li>
                    <li class="flex items-center gap-3">
                        icon(
                            data: iconify_icon!("lucide:zap"),
                            attrs: attributes! { class="size-4" }
                        )
                        "Electricity bills netted against rent"
                    </li>
                    <li class="flex items-center gap-3">
                        icon(
                            data: iconify_icon!("lucide:chart-column"),
                            attrs: attributes! { class="size-4" }
                        )
                        "Trends across months and years"
                    </li>
                </ul>
            </div>
        </aside>
        <main class="relative flex min-h-svh flex-col">
            <div class="flex items-center justify-between p-4">
                <div
                    class="flex items-center gap-2 font-semibold tracking-tight lg:invisible"
                >
                    brand_mark()
                    "Rent Record"
                </div>
                theme_menu()
            </div>
            <div class="flex flex-1 items-center justify-center px-4 pb-16">
                <div class="rise w-full max-w-sm">(child)</div>
            </div>
        </main>
    </div>
})
}

/// Google button plus the email-or-username/password form.
#[component]
pub async fn sign_in_card(cx: &Cx, error: Option<&str>, email: &str) -> Result<impl View> {
  let pending = signal(cx, || false);

  Ok(view! {
    <div class="flex flex-col gap-6">
        <div class="flex flex-col gap-2">
            <h1 class="text-2xl font-semibold tracking-tight">"Welcome back"</h1>
            <p class="text-sm text-muted-foreground">
                "Sign in to see the rent record."
            </p>
        </div>
        <a
            href=(href!(crate::features::auth::google))
            class=(topcoat::view::class!(
                button_variants(ButtonVariant::Outline, ButtonSize::Md),
                "h-10 w-full gap-2 bg-card shadow-xs",
            ))
        >
            google_icon()
            "Continue with Google"
        </a>
        <div class="flex items-center gap-3 text-xs text-muted-foreground uppercase">
            <span class="h-px flex-1 bg-border"></span>
            "or"
            <span class="h-px flex-1 bg-border"></span>
        </div>
        <form
            method="post"
            action=(href!(crate::features::auth::sign_in))
            class="flex flex-col gap-4"
            @submit=$(|_e: Event| pending.set(true))
        >
            <div class="flex flex-col gap-2">
                label(attrs: attributes! { for="email" }, "Email or username")
                input(
                    attrs: attributes! {
                        id="email"
                        name="email"
                        type="text"
                        class="h-10"
                        placeholder="you@example.com"
                        autocomplete="username"
                        autocapitalize="none"
                        spellcheck="false"
                        required=""
                        value=(email)
                    }
                )
            </div>
            <div class="flex flex-col gap-2">
                label(attrs: attributes! { for="password" }, "Password")
                input(
                    attrs: attributes! {
                        id="password"
                        name="password"
                        type="password"
                        class="h-10"
                        autocomplete="current-password"
                        required=""
                    }
                )
            </div>
            if let Some(error) = error {
                <p
                    class="flex items-center gap-2 rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-sm text-destructive first-letter:uppercase"
                    role="alert"
                >
                    icon(
                        data: iconify_icon!("lucide:circle-alert"),
                        attrs: attributes! { class="size-4 shrink-0" }
                    )
                    <span class="first-letter:uppercase">(error)</span>
                </p>
            }
            button(
                attrs: attributes! {
                    type="submit"
                    class="h-10 w-full"
                    :disabled=$(pending.get())
                },
                <span class="contents" :hidden=$(!pending.get())>
                    icon(
                        data: iconify_icon!("lucide:loader-circle"),
                        attrs: attributes! { class="size-4 animate-spin" }
                    )
                    "Signing in…"
                </span>
                <span class="contents" :hidden=$(pending.get())>
                    "Sign in"
                    icon(
                        data: iconify_icon!("lucide:arrow-right"),
                        attrs: attributes! { class="size-4" }
                    )
                </span>
            )
        </form>
        <p class="text-center text-xs text-muted-foreground">
            "Accounts are managed on the shared sign-in server."
        </p>
    </div>
})
}

/// Signed in, but without a role here.
#[component]
pub async fn no_access(cx: &Cx, user: &User) -> Result<impl View> {
  Ok(view! {
    <div class="flex flex-col items-center gap-5 text-center">
        <span
            class="inline-flex size-14 items-center justify-center rounded-2xl bg-secondary text-secondary-foreground"
        >
            icon(
                data: iconify_icon!("lucide:lock-keyhole"),
                attrs: attributes! { class="size-6" }
            )
        </span>
        <div class="flex flex-col gap-2">
            <h1 class="text-2xl font-semibold tracking-tight">"No access yet"</h1>
            <p class="text-sm text-muted-foreground">
                "You're signed in as "
                <span class="font-medium text-foreground">(&user.email)</span>
                ", but this account can't view the rent record. Ask an admin to give it access."
            </p>
        </div>
        <form
            method="post"
            action=(href!(crate::features::auth::sign_out))
            class="w-full"
        >
            button(
                variant: ButtonVariant::Outline,
                attrs: attributes! { type="submit" class="w-full" },
                icon(
                    data: iconify_icon!("lucide:log-out"),
                    attrs: attributes! { class="size-4" }
                )
                "Sign in with another account"
            )
        </form>
    </div>
})
}

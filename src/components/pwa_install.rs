//! "Install the app" card at the bottom of the home page, plus the iPhone /
//! iPad steps dialog. Rendered hidden; `assets/pwa.js` shows it only when the
//! browser can install the app (or on iOS, where installing is manual) and
//! never inside the installed app.

use topcoat::{
  Result,
  context::Cx,
  icon::{icon, iconify::iconify_icon},
  view::{View, attributes, component, view},
};

use super::auth_screens::brand_mark;
use super::button::{ButtonVariant, button};
use crate::t;

/// One numbered step in the iOS dialog.
#[component]
async fn step(cx: &Cx, n: &str, glyph: topcoat::icon::IconData, text: &str) -> Result<impl View> {
  Ok(view! {
    <li class="flex items-center gap-3">
        <span
            class="inline-flex size-7 shrink-0 items-center justify-center rounded-full bg-primary/10 text-xs font-semibold text-primary"
        >
            (n)
        </span>
        <span class="flex-1 text-sm">(text)</span>
        icon(data: glyph, attrs: attributes! { class="size-5 text-muted-foreground" })
    </li>
})
}

#[component]
pub async fn pwa_install(cx: &Cx) -> Result<impl View> {
  let step_share = t!(pwa_step_share).resolve(cx);
  let step_choose = t!(pwa_step_choose).resolve(cx);
  let step_add = t!(pwa_step_add).resolve(cx);
  Ok(view! {
    <section id="pwa-install" hidden="" class="mx-auto w-full max-w-5xl px-4 pb-8">
        <div
            class="flex items-center gap-3 rounded-xl border border-dashed border-primary/30 bg-card/70 p-3 shadow-xs"
        >
            brand_mark()
            <div class="flex min-w-0 flex-1 flex-col">
                <span class="text-sm font-medium">(t!(pwa_title))</span>
                <span class="truncate text-xs text-muted-foreground">
                    (t!(pwa_subtitle))
                </span>
            </div>
            button(
                attrs: attributes! { id="pwa-install-button" type="button" class="gap-2" },
                icon(
                    data: iconify_icon!("lucide:download"),
                    attrs: attributes! { class="size-4" }
                )
                (t!(pwa_install))
            )
        </div>
    </section>

    <dialog
        id="pwa-ios-steps"
        aria-labelledby="pwa-ios-title"
        class="m-auto w-[calc(100%-2rem)] max-w-sm rounded-xl border border-border bg-card p-0 text-card-foreground shadow-lg backdrop:bg-black/50"
    >
        <div class="flex flex-col gap-5 p-6">
            <div class="flex items-center gap-3">
                brand_mark()
                <h2 id="pwa-ios-title" class="text-lg leading-none font-semibold">
                    (t!(pwa_ios_title))
                </h2>
            </div>
            <ol class="flex flex-col gap-4">
                step(n: "1", glyph: iconify_icon!("lucide:share"), text: &step_share)
                step(
                    n: "2",
                    glyph: iconify_icon!("lucide:square-plus"),
                    text: &step_choose
                )
                step(n: "3", glyph: iconify_icon!("lucide:check"), text: &step_add)
            </ol>
            <p class="text-xs text-muted-foreground">(t!(pwa_ios_hint))</p>
            <div class="flex justify-end">
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! { type="button" data-close="" },
                    (t!(common_done))
                )
            </div>
        </div>
    </dialog>
})
}

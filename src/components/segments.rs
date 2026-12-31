//! Segmented controls: a row of buttons, one of them pressed.

use topcoat::{
  Result,
  context::Cx,
  icon::{IconData, icon},
  runtime::{Event, Signal},
  view::{View, attributes, component, view},
};

/// The box around the buttons.
pub const SEGMENTS: &str =
  "inline-flex w-fit flex-wrap items-center gap-1 rounded-lg border bg-muted/60 p-1";

pub const SEGMENT: &str = "inline-flex cursor-pointer items-center gap-1.5 rounded-md px-3 py-1 \
  text-xs font-medium text-muted-foreground transition-colors outline-none hover:text-foreground \
  focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-pressed:bg-background \
  aria-pressed:text-foreground aria-pressed:shadow-xs";

/// Picks one of `options` (`(value, text)`).
#[component]
pub async fn segments(
  cx: &Cx,
  /// Accessible name of the group.
  label: &str,
  options: &[(&str, String)],
  value: &Signal<String>,
) -> Result<impl View> {
  Ok(view! {
    <div class=(SEGMENTS) role="group" aria-label=(label)>
        for (option, text) in options {
            let option = (*option).to_owned();
            <button
                type="button"
                class=(SEGMENT)
                :aria-pressed=$(if value.get() == option { "true" } else { "false" })
                @click=$(|_e: Event| value.set(option.clone()))
            >
                (text)
            </button>
        }
    </div>
})
}

/// One choice of [`switch`].
pub struct Choice<'a> {
  pub on: bool,
  pub glyph: IconData,
  pub text: &'a str,
  pub disabled: bool,
}

/// Picks between two choices, for a `bool` signal.
#[component]
pub async fn switch(
  cx: &Cx,
  label: &str,
  value: &Signal<bool>,
  choices: [Choice<'_>; 2],
) -> Result<impl View> {
  Ok(view! {
    <div class=(SEGMENTS) role="group" aria-label=(label)>
        for choice in choices {
            let on = choice.on;
            <button
                type="button"
                class=(SEGMENT)
                disabled=(choice.disabled)
                :aria-pressed=$(if value.get() == on { "true" } else { "false" })
                @click=$(|_e: Event| value.set(on))
            >
                icon(data: choice.glyph, attrs: attributes! { class="size-3.5" })
                (choice.text)
            </button>
        }
    </div>
})
}

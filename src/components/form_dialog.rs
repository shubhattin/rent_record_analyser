//! Dialogs that run a procedure: [`form_dialog`] (forms and confirmations),
//! its building blocks, and [`submit!`], the handler of the confirm button.

use topcoat::{
  Result,
  context::Cx,
  icon::{IconData, icon, iconify::iconify_icon},
  runtime::{Event, Signal},
  view::{Attributes, Child, View, attributes, component, view},
};

use super::button::{ButtonVariant, button};
use super::dialog::{
  dialog, dialog_content, dialog_description, dialog_footer, dialog_header, dialog_title,
};
use crate::t;

/// Click handler that runs a procedure returning `Result<Result<String, String>>`.
///
/// On success it closes the dialog, shows a toast (the title given with `ok`, the
/// returned text below it) and bumps `version`. A failure is shown in the dialog
/// (`error <signal>`, it stays open) or as a toast (`failed "<title>"`, it closes).
/// `then { … }` runs after a success, `always { … }` in both cases, and
/// `otherwise { … }` after a failure shown as a toast.
///
/// ```ignore
/// submit: attributes! {
///     @click=(submit!((open, saving, toast, version) save_proc(id.get()); ok "Saved"; error error))
/// }
/// ```
macro_rules! submit {
  (
    ($open:ident, $saving:ident, $toast:ident, $version:ident)
    $call:ident ($($args:tt)*);
    ok $ok:tt;
    error $error:ident
    $(; then { $($then:tt)* })?
    $(; always { $($always:tt)* })?
  ) => {
    topcoat::runtime::expr!(async |_e: topcoat::runtime::Event| {
      $saving.set(true);
      let result = $call($($args)*).await;
      $saving.set(false);
      $($($always)*)?
      if result.is_ok() {
        $open.set(false);
        $($($then)*)?
        $toast.set(crate::components::toast::Toast {
          seq: $toast.get().seq + 1,
          kind: "success".to_owned(),
          title: $ok.to_owned(),
          description: result.unwrap(),
        });
        $version.increment();
      } else {
        $error.set(result.unwrap_err());
      }
    })
  };
  (
    ($open:ident, $saving:ident, $toast:ident, $version:ident)
    $call:ident ($($args:tt)*);
    ok $ok:tt;
    failed $failed:tt
    $(; then { $($then:tt)* })?
    $(; otherwise { $($otherwise:tt)* })?
  ) => {
    topcoat::runtime::expr!(async |_e: topcoat::runtime::Event| {
      $saving.set(true);
      let result = $call($($args)*).await;
      $saving.set(false);
      $open.set(false);
      if result.is_ok() {
        $($($then)*)?
        $toast.set(crate::components::toast::Toast {
          seq: $toast.get().seq + 1,
          kind: "success".to_owned(),
          title: $ok.to_owned(),
          description: result.unwrap(),
        });
        $version.increment();
      } else {
        $toast.set(crate::components::toast::Toast {
          seq: $toast.get().seq + 1,
          kind: "error".to_owned(),
          title: $failed.to_owned(),
          description: result.unwrap_err(),
        });
        $($($otherwise)*)?
      }
    })
  };
}
pub(crate) use submit;

/// Colour of a [`form_dialog`]'s icon badge; `Danger` also makes the button red.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Tone {
  #[default]
  Primary,
  Success,
  Danger,
}

/// The dialog and its panel. Escape and (unless `alert`) a click outside close it,
/// except while `locked`. The header must hold an element with the id `<id>-title`.
#[component]
pub async fn dialog_frame(
  cx: &Cx,
  id: &str,
  open: &Signal<bool>,
  locked: &Signal<bool>,
  /// Asks for an answer: `role="alertdialog"`.
  #[default]
  alert: bool,
  /// Room for two columns of fields.
  #[default]
  wide: bool,
  #[into] header: Child<'_>,
  #[default] child: Child<'_>,
) -> Result<impl View> {
  let dialog_id = id.to_owned();
  let title_id = format!("{id}-title");
  let description_id = format!("{id}-description");
  Ok(view! {
    dialog(
        open: $(open.get()),
        attrs: attributes! {
            id=(id)
            aria-labelledby=(&title_id)
            if alert {
                role="alertdialog"
                aria-describedby=(&description_id)
            }
            @keydown=$(|e: Event| if e.key == "Escape" {
                if !locked.get() {
                    open.set(false);
                }
            })
            if !alert {
                @click=$(|e: Event| if e.target.id == dialog_id {
                    if !locked.get() {
                        open.set(false);
                    }
                })
            }
        },
        dialog_content(
            attrs: attributes! { class=(if wide { "sm:max-w-lg" } else { "sm:max-w-md" }) },
            dialog_header((header))
            (child)
        )
    )
})
}

/// A dialog with a title, a description, an optional body (the child content), an
/// error line and two buttons: one closes it, the other runs `submit` (see
/// [`submit!`]).
#[component]
pub async fn form_dialog(
  cx: &Cx,
  id: &str,
  open: &Signal<bool>,
  saving: &Signal<bool>,
  /// Shown above the buttons while not empty.
  #[default]
  error: Option<&Signal<String>>,
  #[into] title: Child<'_>,
  #[into] description: Child<'_>,
  #[default] badge: Option<IconData>,
  #[default] tone: Tone,
  #[default] alert: bool,
  #[default] wide: bool,
  /// The closing button's text; "Cancel" when not given.
  #[default]
  cancel_text: Option<&str>,
  submit_text: &str,
  /// The button's icon (the spinner replaces it while saving).
  #[default]
  glyph: Option<IconData>,
  submit: Attributes,
  #[default] child: Child<'_>,
) -> Result<impl View> {
  let title_id = format!("{id}-title");
  let description_id = format!("{id}-description");
  let cancel_text = match cancel_text {
    Some(text) => text.to_owned(),
    None => t!(common_cancel).resolve(cx).into_owned(),
  };
  let badge_class = topcoat::view::class!(
    "inline-flex size-9 shrink-0 items-center justify-center rounded-xl",
    match tone {
      Tone::Primary => "bg-primary/10 text-primary",
      Tone::Success => "bg-emerald-500/10 text-emerald-700 dark:text-emerald-400",
      Tone::Danger => "bg-destructive/10 text-destructive",
    },
  );
  Ok(view! {
    dialog_frame(
        id: id,
        open: open,
        locked: saving,
        alert: alert,
        wide: wide,
        header: view! {
            <div class="flex items-start gap-3">
                if let Some(badge) = badge {
                    <span class=(badge_class)>
                        icon(data: badge, attrs: attributes! { class="size-4" })
                    </span>
                }
                <div class="flex min-w-0 flex-col gap-1.5">
                    dialog_title(attrs: attributes! { id=(&title_id) }, (title))
                    dialog_description(
                        attrs: attributes! { id=(&description_id) },
                        (description)
                    )
                </div>
            </div>
        },
        (child)
        if let Some(error) = error {
            form_error(error: error)
        }
        dialog_footer(
            button(
                variant: ButtonVariant::Outline,
                attrs: attributes! {
                    type="button"
                    :disabled=$(saving.get())
                    @click=$(|_e: Event| open.set(false))
                },
                (&cancel_text)
            )
            button(
                variant: if tone == Tone::Danger {
                    ButtonVariant::Destructive
                } else {
                    ButtonVariant::Primary
                },
                attrs: attributes! {
                    type="button"
                    class="gap-2"
                    :disabled=$(saving.get())
                    (submit)
                },
                busy_icon(busy: saving, glyph: glyph)
                (submit_text)
            )
        )
    )
})
}

/// The error line under a form (hidden while empty).
#[component]
pub async fn form_error(cx: &Cx, error: &Signal<String>) -> Result<impl View> {
  Ok(view! {
    <p
        class="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-sm text-destructive"
        role="alert"
        :hidden=$(error.get().is_empty())
    >
        $(error.get())
    </p>
})
}

/// The spinner shown in a button while `busy`, in place of `glyph`.
#[component]
pub async fn busy_icon(cx: &Cx, busy: &Signal<bool>, glyph: Option<IconData>) -> Result<impl View> {
  Ok(view! {
    <span class="contents" :hidden=$(!busy.get())>
        icon(
            data: iconify_icon!("lucide:loader-circle"),
            attrs: attributes! { class="size-4 animate-spin" }
        )
    </span>
    if let Some(glyph) = glyph {
        <span class="contents" :hidden=$(busy.get())>
            icon(data: glyph, attrs: attributes! { class="size-4" })
        </span>
    }
})
}

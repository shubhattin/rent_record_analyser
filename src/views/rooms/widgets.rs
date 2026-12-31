//! Pieces shared by the rooms page: form fields bound to signals, the stay
//! terms and renter fields, the upload button, the photo/document cropper dialog (driven
//! by `assets/cropper.js`) and small helpers.

use topcoat::{
  Result,
  context::Cx,
  icon::{IconData, icon, iconify::iconify_icon},
  runtime::{Event, Signal},
  view::{View, attributes, component, view},
};

use crate::components::button::{ButtonSize, ButtonVariant, button, button_variants};
use crate::components::input::input;
use crate::components::label::label;
use crate::features::rooms::{MONEY_MAX, OCCUPANTS_MAX, RoomState};

/// What the page's procedures return: a toast text, or the message to show.
pub type Answer = std::result::Result<String, String>;

/// Native `<select>` styled like the inputs.
pub const SELECT: &str = "h-9 w-full min-w-0 cursor-pointer rounded-lg border border-input bg-card px-2.5 \
  text-sm shadow-xs outline-none transition-[color,box-shadow,border-color] \
  focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 dark:bg-input/30";

/// Multi-line text styled like the inputs.
pub const TEXTAREA: &str = "min-h-16 w-full min-w-0 rounded-lg border border-input bg-transparent px-3 py-2 \
  text-sm shadow-xs outline-none transition-[color,box-shadow,border-color] \
  placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] \
  focus-visible:ring-ring/50 dark:bg-input/30";

/// Badge colours per room state.
pub fn state_badge(state: RoomState) -> &'static str {
  match state {
    RoomState::Occupied => "border-primary/30 bg-primary/10 text-primary",
    RoomState::Vacant => {
      "border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
    }
    RoomState::NotRentable => "border-border bg-muted text-muted-foreground",
  }
}

pub fn state_icon(state: RoomState) -> IconData {
  match state {
    RoomState::Occupied => iconify_icon!("lucide:user-round-check"),
    RoomState::Vacant => iconify_icon!("lucide:door-open"),
    RoomState::NotRentable => iconify_icon!("lucide:ban"),
  }
}

/// A labelled one-line input bound to `value`.
#[component]
pub async fn text_field(
  cx: &Cx,
  id: &str,
  title: &str,
  value: &Signal<String>,
  #[default] kind: Option<&str>,
  #[default] placeholder: Option<&str>,
  #[default] hint: Option<&str>,
  #[default] required: bool,
) -> Result<impl View> {
  let kind = kind.unwrap_or("text").to_owned();
  let mode = match kind.as_str() {
    "number" => "numeric",
    "tel" => "tel",
    _ => "text",
  };
  let placeholder = placeholder.unwrap_or("").to_owned();
  Ok(view! {
    <div class="flex min-w-0 flex-col gap-1.5">
        label(
            attrs: attributes! { for=(id) },
            (title)
            if !required {
                <span class="font-normal text-muted-foreground">" (optional)"</span>
            }
        )
        input(
            attrs: attributes! {
                id=(id)
                type=(&kind)
                inputmode=(mode)
                placeholder=(&placeholder)
                autocomplete="off"
                :value=$(value.get())
                @input=$(|e: Event| value.set(e.target.value))
            }
        )
        if let Some(hint) = hint {
            <p class="text-xs text-muted-foreground">(hint)</p>
        }
    </div>
})
}

/// A labelled textarea bound to `value`.
#[component]
pub async fn notes_field(
  cx: &Cx,
  id: &str,
  value: &Signal<String>,
  #[default(2)] rows: u8,
) -> Result<impl View> {
  Ok(view! {
    <div class="flex flex-col gap-1.5">
        label(
            attrs: attributes! { for=(id) },
            "Notes"
            <span class="font-normal text-muted-foreground">" (optional)"</span>
        )
        <textarea
            id=(id)
            rows=(rows)
            maxlength="1000"
            class=(TEXTAREA)
            :value=$(value.get())
            @input=$(|e: Event| value.set(e.target.value))
        ></textarea>
    </div>
})
}

/// A labelled `<select>` of `(value, text)` options bound to `value`.
#[component]
pub async fn select_field(
  cx: &Cx,
  id: &str,
  title: &str,
  value: &Signal<String>,
  options: &[(String, String)],
) -> Result<impl View> {
  Ok(view! {
    <div class="flex flex-col gap-1.5">
        label(attrs: attributes! { for=(id) }, (title))
        <select
            id=(id)
            class=(SELECT)
            :value=$(value.get())
            @change=$(|e: Event| value.set(e.target.value))
        >
            for (option, text) in options {
                <option value=(option)>(text)</option>
            }
        </select>
    </div>
})
}

/// Rent, deposit, occupants and notes of a stay.
#[component]
pub async fn terms_fields(
  cx: &Cx,
  prefix: &str,
  rent: &Signal<String>,
  deposit: &Signal<String>,
  occupants: &Signal<String>,
  notes: &Signal<String>,
) -> Result<impl View> {
  let rent_id = format!("{prefix}-rent");
  let deposit_id = format!("{prefix}-deposit");
  let occupants_id = format!("{prefix}-occupants");
  let notes_id = format!("{prefix}-notes");
  let money_max = MONEY_MAX.to_string();
  let occupants_max = OCCUPANTS_MAX.to_string();
  Ok(view! {
    <div class="grid grid-cols-2 gap-3">
        for (id, title, value) in [
            (&rent_id, "Monthly rent", rent),
            (&deposit_id, "Deposit", deposit),
        ] {
            <div class="flex min-w-0 flex-col gap-1.5">
                label(
                    attrs: attributes! { for=(id) },
                    (title)
                    <span class="font-normal text-muted-foreground">" (optional)"</span>
                )
                <div class="relative">
                    <span
                        class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-sm text-muted-foreground"
                    >
                        "₹"
                    </span>
                    input(
                        attrs: attributes! {
                            id=(id)
                            type="number"
                            inputmode="numeric"
                            min="0"
                            max=(&money_max)
                            class="pl-7 tabular-nums"
                            :value=$(value.get())
                            @input=$(|e: Event| value.set(e.target.value))
                        }
                    )
                </div>
            </div>
        }
        <div class="col-span-2 flex min-w-0 flex-col gap-1.5 sm:col-span-1">
            label(
                attrs: attributes! { for=(&occupants_id) },
                "People living there"
                <span class="font-normal text-muted-foreground">" (optional)"</span>
            )
            input(
                attrs: attributes! {
                    id=(&occupants_id)
                    type="number"
                    inputmode="numeric"
                    min="1"
                    max=(&occupants_max)
                    class="tabular-nums"
                    :value=$(occupants.get())
                    @input=$(|e: Event| occupants.set(e.target.value))
                }
            )
        </div>
    </div>
    notes_field(id: &notes_id, value: notes)
})
}

/// Name, phone, date of birth, age and notes of a renter.
#[component]
pub async fn renter_fields(
  cx: &Cx,
  prefix: &str,
  name: &Signal<String>,
  phone: &Signal<String>,
  dob: &Signal<String>,
  age: &Signal<String>,
  notes: &Signal<String>,
  /// Example values in the empty name and phone.
  #[default]
  examples: bool,
) -> Result<impl View> {
  let id = |field: &str| format!("{prefix}-{field}");
  let (name_id, phone_id, dob_id) = (id("name"), id("phone"), id("dob"));
  let (age_id, notes_id) = (id("age"), id("notes"));
  Ok(view! {
    <div class="flex flex-col gap-4">
        <div class="grid gap-3 sm:grid-cols-2">
            text_field(
                id: &name_id,
                title: "Name",
                value: name,
                required: true,
                placeholder: examples.then_some("Full name")
            )
            text_field(
                id: &phone_id,
                title: "Phone",
                value: phone,
                kind: Some("tel"),
                placeholder: examples.then_some("98765 43210")
            )
            text_field(
                id: &dob_id,
                title: "Date of birth",
                value: dob,
                kind: Some("date")
            )
            text_field(
                id: &age_id,
                title: "Age",
                value: age,
                kind: Some("number"),
                hint: Some("If the date of birth isn't known")
            )
        </div>
        notes_field(id: &notes_id, value: notes)
    </div>
})
}

/// A file picker styled as a button. `assets/cropper.js` handles the chosen
/// file: crop and resize photos, then upload them to `url`.
#[component]
pub async fn upload_button(
  cx: &Cx,
  url: &str,
  /// `photo` (square crop, small) or `doc` (free crop, large; PDFs allowed).
  mode: &str,
  /// Shown as the cropper's title.
  title: &str,
  text: &str,
  #[default] small: bool,
) -> Result<impl View> {
  let accept = if mode == "doc" {
    "image/*,application/pdf"
  } else {
    "image/*"
  };
  let classes = topcoat::view::class!(
    button_variants(
      ButtonVariant::Outline,
      if small {
        ButtonSize::Sm
      } else {
        ButtonSize::Md
      }
    ),
    "relative cursor-pointer gap-1.5 focus-within:border-ring focus-within:ring-[3px] focus-within:ring-ring/50",
  );
  Ok(view! {
    <label class=(classes)>
        icon(
            data: if mode == "doc" {
                iconify_icon!("lucide:file-up")
            } else {
                iconify_icon!("lucide:camera")
            },
            attrs: attributes! { class="size-4" }
        )
        (text)
        <input
            type="file"
            class="sr-only"
            accept=(accept)
            data-upload=(url)
            data-mode=(mode)
            data-title=(title)
        >
    </label>
})
}

/// The crop / upload dialog, opened by `assets/cropper.js` when a file is
/// picked. A native modal `<dialog>` (top layer), so it is safe anywhere.
#[component]
pub async fn cropper_dialog(
  cx: &Cx,
  version: &Signal<usize>,
  toast: &Signal<crate::components::toast::Toast>,
) -> Result<impl View> {
  let tool = "inline-flex cursor-pointer items-center gap-1.5 rounded-md border bg-background px-2.5 py-1.5 \
    text-xs font-medium shadow-xs transition-colors hover:bg-muted aria-pressed:border-primary \
    aria-pressed:bg-primary/10 aria-pressed:text-primary";
  Ok(view! {
    // Clicked by cropper.js after an upload; its value is the server's message.
    <button
        id="rooms-refresh"
        type="button"
        hidden=""
        @click=$(|e: Event| {
            toast.set(
                crate::components::toast::Toast {
                    seq: toast.get().seq + 1,
                    kind: "success".to_owned(),
                    title: "Uploaded".to_owned(),
                    description: e.target.value,
                },
            );
            version.increment();
        })
    ></button>
    <dialog
        id="cropper"
        aria-labelledby="cropper-title"
        class="m-auto w-[calc(100%-1.5rem)] max-w-2xl rounded-xl border border-border bg-card p-0 text-card-foreground shadow-lg backdrop:bg-black/60"
    >
        <div class="flex flex-col gap-4 p-4 sm:p-5">
            <div class="flex items-center gap-3">
                <span
                    class="inline-flex size-9 shrink-0 items-center justify-center rounded-xl bg-primary/10 text-primary"
                >
                    icon(
                        data: iconify_icon!("lucide:crop"),
                        attrs: attributes! { class="size-4" }
                    )
                </span>
                <div class="flex min-w-0 flex-col">
                    <h2 id="cropper-title" class="truncate text-base font-semibold">
                        "Upload"
                    </h2>
                    <p
                        id="cropper-info"
                        class="text-xs text-muted-foreground tabular-nums"
                    ></p>
                </div>
            </div>
            <div id="cropper-image" class="flex flex-col gap-3">
                <div class="flex flex-wrap items-center gap-1.5">
                    <button
                        type="button"
                        class=(tool)
                        data-crop-rotate="-1"
                        title="Rotate left"
                    >
                        icon(
                            data: iconify_icon!("lucide:rotate-ccw"),
                            attrs: attributes! { class="size-3.5" }
                        )
                        "Left"
                    </button>
                    <button
                        type="button"
                        class=(tool)
                        data-crop-rotate="1"
                        title="Rotate right"
                    >
                        icon(
                            data: iconify_icon!("lucide:rotate-cw"),
                            attrs: attributes! { class="size-3.5" }
                        )
                        "Right"
                    </button>
                    <span class="mx-1 h-5 w-px bg-border"></span>
                    <button
                        type="button"
                        class=(tool)
                        data-crop-aspect="free"
                        aria-pressed="false"
                    >
                        "Free"
                    </button>
                    <button
                        type="button"
                        class=(tool)
                        data-crop-aspect="1"
                        aria-pressed="false"
                    >
                        "Square"
                    </button>
                    <button
                        type="button"
                        class=(tool)
                        data-crop-aspect="1.586"
                        aria-pressed="false"
                    >
                        "ID card"
                    </button>
                    <button
                        type="button"
                        class=(tool)
                        data-crop-aspect="0.707"
                        aria-pressed="false"
                    >
                        "Page"
                    </button>
                    <button type="button" class=(tool) data-crop-reset="">
                        "Whole image"
                    </button>
                </div>
                <div
                    id="cropper-stage"
                    class="flex min-h-40 touch-none items-center justify-center overflow-hidden rounded-lg bg-muted/60 select-none"
                >
                    <div id="cropper-frame" class="relative">
                        <canvas id="cropper-canvas" class="block"></canvas>
                        <div
                            id="cropper-box"
                            class="absolute cursor-move border-2 border-white shadow-[0_0_0_9999px_rgb(0_0_0/0.5)] outline outline-1 outline-black/40"
                        >
                            <div
                                class="pointer-events-none absolute inset-0 grid grid-cols-3 grid-rows-3"
                            >
                                <span class="border-r border-b border-white/40"></span>
                                <span class="border-r border-b border-white/40"></span>
                                <span class="border-b border-white/40"></span>
                                <span class="border-r border-b border-white/40"></span>
                                <span class="border-r border-b border-white/40"></span>
                                <span class="border-b border-white/40"></span>
                                <span class="border-r border-white/40"></span>
                                <span class="border-r border-white/40"></span>
                                <span></span>
                            </div>
                            for (h, pos) in [
                                ("nw", "-top-2 -left-2 cursor-nwse-resize"),
                                ("ne", "-top-2 -right-2 cursor-nesw-resize"),
                                ("sw", "-bottom-2 -left-2 cursor-nesw-resize"),
                                ("se", "-right-2 -bottom-2 cursor-nwse-resize"),
                            ] {
                                <span
                                    data-h=(h)
                                    class=(format!(
                                        "absolute size-4 rounded-full border-2 border-white bg-primary shadow {pos}",
                                    ))
                                ></span>
                            }
                        </div>
                    </div>
                </div>
                <p class="text-xs text-muted-foreground">
                    "Drag the box to move it, the corners to resize. Saved as a compressed WebP image."
                </p>
            </div>
            <div
                id="cropper-pdf"
                hidden=""
                class="flex items-center gap-3 rounded-lg border bg-muted/40 p-4"
            >
                icon(
                    data: iconify_icon!("lucide:file-text"),
                    attrs: attributes! { class="size-8 text-muted-foreground" }
                )
                <div class="flex min-w-0 flex-col">
                    <span id="cropper-pdf-name" class="truncate text-sm font-medium"></span>
                    <span class="text-xs text-muted-foreground">
                        "PDFs are uploaded as they are (4 MB at most)."
                    </span>
                </div>
            </div>
            <p
                id="cropper-error"
                hidden=""
                role="alert"
                class="rounded-lg border border-destructive/30 bg-destructive/10 px-3 py-2 text-sm text-destructive"
            ></p>
            <div class="flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! { id="cropper-cancel" type="button" },
                    "Cancel"
                )
                button(
                    attrs: attributes! { id="cropper-save" type="button" class="gap-2" },
                    <span id="cropper-spin" hidden="" class="contents">
                        icon(
                            data: iconify_icon!("lucide:loader-circle"),
                            attrs: attributes! { class="size-4 animate-spin" }
                        )
                    </span>
                    icon(
                        data: iconify_icon!("lucide:upload"),
                        attrs: attributes! { class="size-4" }
                    )
                    "Upload"
                )
            </div>
        </div>
    </dialog>
})
}

/// `₹5,000/mo` style rent text.
pub fn rent_text(rent: Option<i64>) -> Option<String> {
  rent.map(|r| format!("{}/mo", crate::features::records::inr(r)))
}

/// `2026-03-05` for date inputs (empty for `None`).
pub fn date_value(date: Option<chrono::NaiveDate>) -> String {
  date
    .map(|d| d.format("%Y-%m-%d").to_string())
    .unwrap_or_default()
}

/// Number for inputs (empty for `None`).
pub fn num_value<T: ToString>(value: Option<T>) -> String {
  value.map(|v| v.to_string()).unwrap_or_default()
}

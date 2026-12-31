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
use crate::entities::{renter_phones, tenancies, tenancy_rent_changes};
use crate::features::lang::short_month_label;
use crate::features::records::inr;
use crate::features::rooms::{MONEY_MAX, OCCUPANTS_MAX, RoomState, phone_text};
use crate::{t, tr};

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
                " "
                <span class="font-normal text-muted-foreground">
                    (t!(common_optional))
                </span>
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

/// A labelled ₹ amount bound to `value`. A `signed` one can be negative; it is a
/// text input, because binding the value of a number input erases a typed `-` (the
/// browser reports an empty value until a digit follows).
#[component]
pub async fn money_field(
  cx: &Cx,
  id: &str,
  title: &str,
  value: &Signal<String>,
  #[default] hint: Option<&str>,
  #[default] required: bool,
  #[default] signed: bool,
) -> Result<impl View> {
  let money_max = MONEY_MAX.to_string();
  Ok(view! {
    <div class="flex min-w-0 flex-col gap-1.5">
        label(
            attrs: attributes! { for=(id) },
            (title)
            if !required {
                " "
                <span class="font-normal text-muted-foreground">
                    (t!(common_optional))
                </span>
            }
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
                    if signed {
                        type="text"
                        inputmode="text"
                    } else {
                        type="number"
                        inputmode="numeric"
                        min="0"
                        max=(&money_max)
                    }
                    autocomplete="off"
                    class="pl-7 tabular-nums"
                    :value=$(value.get())
                    @input=$(|e: Event| value.set(e.target.value))
                }
            )
        </div>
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
            (t!(record_field, field: "notes"))
            " "
            <span class="font-normal text-muted-foreground">(t!(common_optional))</span>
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

/// Rent (required), deposit, occupants and notes of a stay.
#[component]
pub async fn terms_fields(
  cx: &Cx,
  prefix: &str,
  rent: &Signal<String>,
  deposit: &Signal<String>,
  occupants: &Signal<String>,
  notes: &Signal<String>,
  /// "Monthly rent" when not given.
  #[default]
  rent_title: Option<&str>,
  #[default] rent_hint: Option<&str>,
) -> Result<impl View> {
  let rent_id = format!("{prefix}-rent");
  let deposit_id = format!("{prefix}-deposit");
  let occupants_id = format!("{prefix}-occupants");
  let notes_id = format!("{prefix}-notes");
  let occupants_max = OCCUPANTS_MAX.to_string();
  let rent_title = match rent_title {
    Some(title) => title.to_owned(),
    None => tr!(cx, rooms_field, what: "monthly_rent"),
  };
  let deposit_title = tr!(cx, rooms_field, what: "deposit");
  Ok(view! {
    <div class="grid grid-cols-2 gap-3">
        money_field(
            id: &rent_id,
            title: &rent_title,
            value: rent,
            hint: rent_hint,
            required: true
        )
        money_field(id: &deposit_id, title: &deposit_title, value: deposit)
        <div class="col-span-2 flex min-w-0 flex-col gap-1.5 sm:col-span-1">
            label(
                attrs: attributes! { for=(&occupants_id) },
                (t!(field_occupants))
                " "
                <span class="font-normal text-muted-foreground">
                    (t!(common_optional))
                </span>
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

/// An optional permanent/home address textarea bound to `value`.
#[component]
pub async fn address_field(cx: &Cx, id: &str, value: &Signal<String>) -> Result<impl View> {
  Ok(view! {
    <div class="flex flex-col gap-1.5">
        label(
            attrs: attributes! { for=(id) },
            (t!(rooms_field, what: "address"))
            " "
            <span class="font-normal text-muted-foreground">(t!(common_optional))</span>
        )
        <textarea
            id=(id)
            rows="2"
            maxlength="500"
            placeholder=(t!(field_address_hint))
            class=(TEXTAREA)
            :value=$(value.get())
            @input=$(|e: Event| value.set(e.target.value))
        ></textarea>
    </div>
})
}

/// Name, primary phone and its label, date of birth, age, address, opening balance
/// and notes of a renter.
#[component]
#[allow(clippy::too_many_arguments)]
pub async fn renter_fields(
  cx: &Cx,
  prefix: &str,
  name: &Signal<String>,
  phone: &Signal<String>,
  phone_label: &Signal<String>,
  dob: &Signal<String>,
  age: &Signal<String>,
  address: &Signal<String>,
  opening_balance: &Signal<String>,
  notes: &Signal<String>,
  /// Example values in the empty name and phone.
  #[default]
  examples: bool,
) -> Result<impl View> {
  let id = |field: &str| format!("{prefix}-{field}");
  let (name_id, phone_id, dob_id) = (id("name"), id("phone"), id("dob"));
  let phone_label_id = id("phone-label");
  let (age_id, address_id, notes_id) = (id("age"), id("address"), id("notes"));
  let opening_id = id("opening");
  let name_title = tr!(cx, rooms_field, what: "name");
  let name_hint = tr!(cx, field_name_hint);
  let phone_title = tr!(cx, field_phone);
  let phone_label_title = tr!(cx, rooms_field, what: "phone_label");
  let phone_label_hint = tr!(cx, field_phone_label_hint);
  let dob_title = tr!(cx, field_dob);
  let age_title = tr!(cx, field_age);
  let age_hint = tr!(cx, field_age_hint);
  Ok(view! {
    <div class="flex flex-col gap-4">
        <div class="grid gap-3 sm:grid-cols-2">
            <div class="sm:col-span-2">
                text_field(
                    id: &name_id,
                    title: &name_title,
                    value: name,
                    required: true,
                    placeholder: examples.then_some(name_hint.as_str())
                )
            </div>
            text_field(
                id: &phone_id,
                title: &phone_title,
                value: phone,
                kind: Some("tel"),
                placeholder: examples.then_some("98765 43210")
            )
            text_field(
                id: &phone_label_id,
                title: &phone_label_title,
                value: phone_label,
                placeholder: Some(phone_label_hint.as_str())
            )
            text_field(id: &dob_id, title: &dob_title, value: dob, kind: Some("date"))
            text_field(
                id: &age_id,
                title: &age_title,
                value: age,
                kind: Some("number"),
                hint: Some(age_hint.as_str())
            )
        </div>
        address_field(id: &address_id, value: address)
        opening_balance_field(id: &opening_id, value: opening_balance)
        notes_field(id: &notes_id, value: notes)
    </div>
})
}

/// Number, label and "Set as primary" of one of a renter's phones.
#[component]
pub async fn phone_fields(
  cx: &Cx,
  prefix: &str,
  phone: &Signal<String>,
  label_text: &Signal<String>,
  primary: &Signal<bool>,
  /// It is the primary number (or their first one): there is nothing to choose.
  always_primary: &Signal<bool>,
) -> Result<impl View> {
  let phone_id = format!("{prefix}-number");
  let label_id = format!("{prefix}-label");
  let number_title = tr!(cx, field_phone_number);
  let label_title = tr!(cx, field_phone_note);
  let label_hint = tr!(cx, field_phone_note_hint);
  Ok(view! {
    <div class="flex flex-col gap-4">
        text_field(
            id: &phone_id,
            title: &number_title,
            value: phone,
            kind: Some("tel"),
            placeholder: Some("98765 43210"),
            required: true
        )
        text_field(
            id: &label_id,
            title: &label_title,
            value: label_text,
            placeholder: Some(label_hint.as_str())
        )
        <label
            class="flex w-fit cursor-pointer items-center gap-2 text-sm font-medium"
            :hidden=$(always_primary.get())
        >
            <input
                type="checkbox"
                class="size-4 cursor-pointer accent-primary"
                :checked=$(primary.get())
                @change=$(|e: Event| primary.set(e.target.checked))
            >
            (t!(field_set_primary))
        </label>
        <p class="text-xs text-muted-foreground" :hidden=$(!always_primary.get())>
            (t!(field_is_primary))
        </p>
    </div>
})
}

/// The star that marks a renter's primary number.
#[component]
pub async fn primary_star(cx: &Cx) -> Result<impl View> {
  Ok(view! {
    <span
        role="img"
        aria-label=(t!(field_primary))
        title=(t!(field_primary))
        class="inline-flex shrink-0 text-amber-500 [&_*]:fill-current"
    >
        icon(
            data: iconify_icon!("lucide:star"),
            attrs: attributes! { class="size-3.5" }
        )
    </span>
})
}

/// Whose or what a phone is (`Wife`, `WhatsApp`).
#[component]
pub async fn phone_label_tag(cx: &Cx, text: &str) -> Result<impl View> {
  Ok(view! {
    <span
        class="max-w-full rounded-md border bg-muted px-1.5 py-0.5 text-xs break-words text-muted-foreground"
    >
        (text)
    </span>
})
}

/// What a renter owed (or had paid ahead) before billing started here.
#[component]
pub async fn opening_balance_field(cx: &Cx, id: &str, value: &Signal<String>) -> Result<impl View> {
  let title = tr!(cx, field_opening);
  let hint = tr!(cx, field_opening_hint);
  Ok(view! {
    money_field(
        id: id,
        title: &title,
        value: value,
        signed: true,
        hint: Some(hint.as_str())
    )
})
}

/// The signals of a "Remove this rent change?" dialog: which one, its
/// description, and whether it is open.
pub type DeleteChange<'a> = (&'a Signal<i32>, &'a Signal<String>, &'a Signal<bool>);

/// The rent a stay started with and its changes (nothing if it never changed),
/// with delete buttons when `delete` is given.
#[component]
pub async fn rent_history(
  cx: &Cx,
  start_rent: i32,
  changes: &[tenancy_rent_changes::Model],
  #[default] delete: Option<DeleteChange<'_>>,
) -> Result<impl View> {
  let started = tr!(cx, rent_started, amount: inr(start_rent.into()));
  Ok(view! {
    if !changes.is_empty() {
        <ul class="flex flex-col gap-0.5 text-xs text-muted-foreground tabular-nums">
            <li>(&started)</li>
            #[key(change.id)]
            for change in changes {
                let id = change.id;
                let line = tr!(
                          cx,
                          rent_from,
                          month: short_month_label(cx, &change.effective_month),
                          amount: inr(change.monthly_rent.into()),
                      );
                let title = line.clone();
                <li class="flex items-center gap-1">
                    <span class="min-w-0">
                        (&line)
                        if let Some(reason) = &change.reason {
                            " · "
                            (reason)
                        }
                    </span>
                    if let Some((delete_id, delete_title, delete_open)) = delete {
                        <button
                            type="button"
                            aria-label=(t!(rent_remove_change))
                            title=(t!(rent_remove_change))
                            class="inline-flex size-5 shrink-0 cursor-pointer items-center justify-center rounded-md outline-none hover:text-destructive focus-visible:ring-[3px] focus-visible:ring-ring/50"
                            @click=$(|_e: Event| {
                                delete_id.set(id);
                                delete_title.set(title.clone());
                                delete_open.set(true);
                            })
                        >
                            icon(
                                data: iconify_icon!("lucide:x"),
                                attrs: attributes! { class="size-3" }
                            )
                        </button>
                    }
                </li>
            }
        </ul>
    }
})
}

/// A file picker styled as a button, and a "Camera" button next to it.
/// `assets/cropper.js` handles the chosen file or the photo taken: crop and resize
/// it, then upload it to `url`.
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
  // Extensions too: some systems don't know newer formats as `image/*`.
  // Omit `.heic,.heif` so iOS Safari auto-converts HEIC photos to JPEG on pick;
  // cropper.js still detects raw HEIC files via magic bytes if picked elsewhere.
  let accept = if mode == "doc" {
    "image/*,.jpg,.jpeg,.jfif,.png,.webp,.avif,.gif,.bmp,application/pdf,.pdf"
  } else {
    "image/*,.jpg,.jpeg,.jfif,.png,.webp,.avif,.gif,.bmp"
  };
  let size = if small {
    ButtonSize::Sm
  } else {
    ButtonSize::Md
  };
  let classes = topcoat::view::class!(
    button_variants(ButtonVariant::Outline, size),
    "relative cursor-pointer gap-1.5 focus-within:border-ring focus-within:ring-[3px] focus-within:ring-ring/50",
  );
  Ok(view! {
    <div class="relative flex flex-wrap items-center gap-1.5">
        <label class=(classes)>
            icon(
                data: if mode == "doc" {
                    iconify_icon!("lucide:file-up")
                } else {
                    iconify_icon!("lucide:image-up")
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
        button(
            variant: ButtonVariant::Outline,
            size: size,
            attrs: attributes! {
                type="button"
                class="gap-1.5"
                title=(t!(upload_camera.title))
                data-camera-upload=(url)
                data-mode=(mode)
                data-title=(title)
            },
            icon(
                data: iconify_icon!("lucide:camera"),
                attrs: attributes! { class="size-4" }
            )
            (t!(upload_camera))
        )
        // Clicked by cropper.js where the page can't open the camera itself: phones
        // then open their own camera app.
        <input
            type="file"
            class="sr-only"
            tabindex="-1"
            aria-hidden="true"
            accept="image/*"
            capture=(if mode == "doc" { "environment" } else { "user" })
            data-upload=(url)
            data-mode=(mode)
            data-title=(title)
            data-camera-fallback=""
        >
    </div>
})
}

/// What `assets/cropper.js` shows itself, as a JSON object in the request's
/// language (`data-texts` of the dialog). `%s` is filled in by the script.
fn cropper_texts(cx: &Cx) -> String {
  serde_json::json!({
    "upload": tr!(cx, upload_action),
    "camera": tr!(cx, upload_camera),
    "heic": tr!(cx, cropper_err_heic),
    "tiff": tr!(cx, cropper_err_tiff),
    "decode": tr!(cx, cropper_err_decode),
    "convert": tr!(cx, cropper_err_convert),
    "too_large": tr!(cx, cropper_err_too_large),
    "denied": tr!(cx, cropper_err_denied),
    "file_too_large": tr!(cx, upload_err_too_large),
    "failed": tr!(cx, cropper_err_failed),
    "photo_not_pdf": tr!(cx, cropper_err_photo_not_pdf),
    "pdf_too_large": tr!(cx, cropper_err_pdf_too_large),
    "pick_photo": tr!(cx, cropper_err_pick_photo),
    "pick_photo_or_pdf": tr!(cx, cropper_err_pick_photo_or_pdf),
    "camera_denied": tr!(cx, cropper_err_camera_denied),
    "camera_none": tr!(cx, cropper_err_camera_none),
    "camera_failed": tr!(cx, cropper_err_camera_failed, detail: "%s"),
    "snap_failed": tr!(cx, cropper_err_snap),
    "camera_paused": tr!(cx, cropper_err_paused),
  })
  .to_string()
}

/// The crop / upload dialog, opened by `assets/cropper.js` when a file is
/// picked or the camera is used. A native modal `<dialog>` (top layer), so it is safe anywhere.
#[component]
pub async fn cropper_dialog(
  cx: &Cx,
  version: &Signal<usize>,
  toast: &Signal<crate::components::toast::Toast>,
) -> Result<impl View> {
  let tool = "inline-flex cursor-pointer items-center gap-1.5 rounded-md border bg-background px-2.5 py-1.5 \
    text-xs font-medium shadow-xs transition-colors hover:bg-muted aria-pressed:border-primary \
    aria-pressed:bg-primary/10 aria-pressed:text-primary";
  let uploaded = tr!(cx, upload_done);
  let texts = cropper_texts(cx);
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
                    title: uploaded.clone(),
                    description: e.target.value,
                },
            );
            version.increment();
        })
    ></button>
    <dialog
        id="cropper"
        aria-labelledby="cropper-title"
        data-texts=(&texts)
        class="m-auto w-[calc(100%-1.5rem)] max-w-2xl rounded-xl border border-border bg-card p-0 text-card-foreground shadow-lg backdrop:bg-black/60"
    >
        // The script's own messages (`text()` in cropper.js).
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
                        (t!(upload_action))
                    </h2>
                    <p
                        id="cropper-info"
                        class="text-xs text-muted-foreground tabular-nums"
                    ></p>
                </div>
            </div>
            <div id="cropper-camera" hidden="" class="flex flex-col gap-3">
                <div
                    class="flex min-h-48 items-center justify-center overflow-hidden rounded-lg bg-black"
                >
                    <video
                        id="cropper-video"
                        autoplay=""
                        playsinline=""
                        muted=""
                        class="max-h-[55vh] w-full object-contain"
                    ></video>
                </div>
                <div class="flex flex-wrap items-center justify-center gap-2">
                    button(
                        variant: ButtonVariant::Outline,
                        attrs: attributes! { id="cropper-flip" type="button" class="gap-2" },
                        icon(
                            data: iconify_icon!("lucide:switch-camera"),
                            attrs: attributes! { class="size-4" }
                        )
                        (t!(cropper_flip))
                    )
                    button(
                        attrs: attributes! { id="cropper-snap" type="button" class="gap-2" },
                        icon(
                            data: iconify_icon!("lucide:camera"),
                            attrs: attributes! { class="size-4" }
                        )
                        (t!(cropper_snap))
                    )
                </div>
                <p class="text-center text-xs text-muted-foreground">
                    (t!(cropper_camera_hint))
                </p>
            </div>
            <div id="cropper-image" class="flex flex-col gap-3">
                <div class="flex flex-wrap items-center gap-1.5">
                    <button
                        id="cropper-retake"
                        type="button"
                        hidden=""
                        class=(tool)
                        title=(t!(cropper_retake.title))
                    >
                        icon(
                            data: iconify_icon!("lucide:camera"),
                            attrs: attributes! { class="size-3.5" }
                        )
                        (t!(cropper_retake))
                    </button>
                    <button
                        type="button"
                        class=(tool)
                        data-crop-rotate="-1"
                        title=(t!(cropper_left.title))
                    >
                        icon(
                            data: iconify_icon!("lucide:rotate-ccw"),
                            attrs: attributes! { class="size-3.5" }
                        )
                        (t!(cropper_left))
                    </button>
                    <button
                        type="button"
                        class=(tool)
                        data-crop-rotate="1"
                        title=(t!(cropper_right.title))
                    >
                        icon(
                            data: iconify_icon!("lucide:rotate-cw"),
                            attrs: attributes! { class="size-3.5" }
                        )
                        (t!(cropper_right))
                    </button>
                    <span class="mx-1 h-5 w-px bg-border"></span>
                    <button
                        type="button"
                        class=(tool)
                        data-crop-aspect="free"
                        aria-pressed="false"
                    >
                        (t!(cropper_aspect, aspect: "free"))
                    </button>
                    <button
                        type="button"
                        class=(tool)
                        data-crop-aspect="1"
                        aria-pressed="false"
                    >
                        (t!(cropper_aspect, aspect: "square"))
                    </button>
                    <button
                        type="button"
                        class=(tool)
                        data-crop-aspect="1.586"
                        aria-pressed="false"
                    >
                        (t!(cropper_aspect, aspect: "card"))
                    </button>
                    <button
                        type="button"
                        class=(tool)
                        data-crop-aspect="0.707"
                        aria-pressed="false"
                    >
                        (t!(cropper_aspect, aspect: "page"))
                    </button>
                    <button type="button" class=(tool) data-crop-reset="">
                        (t!(cropper_whole))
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
                <p class="text-xs text-muted-foreground">(t!(cropper_crop_hint))</p>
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
                        (t!(cropper_pdf_hint))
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
                    (t!(common_cancel))
                )
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! { id="cropper-retry" type="button" hidden="" class="gap-2" },
                    icon(
                        data: iconify_icon!("lucide:camera"),
                        attrs: attributes! { class="size-4" }
                    )
                    (t!(cropper_resume))
                )
                button(
                    variant: ButtonVariant::Outline,
                    attrs: attributes! {
                        id="cropper-choose-file"
                        type="button"
                        hidden=""
                        class="gap-2"
                    },
                    icon(
                        data: iconify_icon!("lucide:file-up"),
                        attrs: attributes! { class="size-4" }
                    )
                    (t!(cropper_choose_file))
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
                    (t!(upload_action))
                )
            </div>
        </div>
    </dialog>
})
}

/// `₹5,000/mo` style rent text.
pub fn rent_text(cx: &Cx, rent: Option<i64>) -> Option<String> {
  rent.map(|r| tr!(cx, rent_per_month, amount: inr(r)))
}

/// The `tel:` link of a phone number.
pub fn tel_href(phone: &str) -> String {
  let digits = phone.chars().filter(|c| c.is_ascii_digit() || *c == '+');
  format!("tel:{}", digits.collect::<String>())
}

/// Longest label shown next to a number in lists.
const SHORT_LABEL: usize = 12;

/// A renter's numbers (primary first) in one line: `98765 43210 (+2)` when there
/// are more, else `98765 43210 (Wife)` if the label is short.
pub fn phones_summary(phones: &[renter_phones::Model]) -> Option<String> {
  let (first, rest) = phones.split_first()?;
  if !rest.is_empty() {
    return Some(format!("{} (+{})", first.phone, rest.len()));
  }
  let label = first.label.as_deref();
  let label = label.filter(|l| l.chars().count() <= SHORT_LABEL);
  Some(phone_text(&first.phone, label))
}

/// Text without any spaces and in lowercase, so that a phone number is found however
/// it is grouped.
pub fn squash(text: &str) -> String {
  text.split_whitespace().collect::<String>().to_lowercase()
}

/// What a search looks in for a renter's phones: every number and label.
pub fn phone_search_fields(phones: &[renter_phones::Model]) -> impl Iterator<Item = &str> {
  phones
    .iter()
    .flat_map(|p| std::iter::once(p.phone.as_str()).chain(p.label.as_deref()))
}

/// `Billed from Dec 2026`, `Billed Dec 2026 – Mar 2027`.
pub fn billing_label(cx: &Cx, stay: &tenancies::Model) -> String {
  let start = short_month_label(cx, &stay.billing_start_month);
  match &stay.billing_end_month {
    None => tr!(cx, billed_from, start),
    Some(end) => tr!(cx, billed_between, start, end: short_month_label(cx, end)),
  }
}

/// Badge text and colours for a renter's balance; `None` when it is settled.
pub fn balance_badge(cx: &Cx, balance: i64) -> Option<(String, &'static str)> {
  match balance {
    0 => None,
    due if due > 0 => Some((
      tr!(cx, balance_due, amount: inr(due)),
      "border-amber-500/30 bg-amber-500/10 text-amber-800 dark:text-amber-300",
    )),
    credit => Some((
      tr!(cx, balance_credit, amount: inr(-credit)),
      "border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300",
    )),
  }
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

#[cfg(test)]
pub mod tests {
  use super::*;
  use crate::features::lang::{Lang, plain, test_cx};
  use crate::utils::db::now;

  /// A renter's numbers from `(phone, label)`; the first one is primary.
  pub fn phones(rows: &[(&str, Option<&str>)]) -> Vec<renter_phones::Model> {
    let phone = |(i, (phone, label)): (usize, &(&str, Option<&str>))| renter_phones::Model {
      id: i as i32 + 1,
      renter_id: 1,
      phone: (*phone).to_owned(),
      label: label.map(str::to_owned),
      is_primary: i == 0,
      created_by: "u".to_owned(),
      created_at: now(),
      updated_at: now(),
    };
    rows.iter().enumerate().map(phone).collect()
  }

  #[test]
  fn phone_lines() {
    let line = |rows: &[(&str, Option<&str>)]| phones_summary(&phones(rows));
    let first = ("98765 43210", Some("Self"));
    assert_eq!(line(&[]), None);
    assert_eq!(line(&[("98765 43210", None)]).unwrap(), "98765 43210");
    assert_eq!(line(&[first]).unwrap(), "98765 43210 (Self)");
    assert_eq!(
      line(&[("98765 43210", Some("Brother-in-law, office"))]).unwrap(),
      "98765 43210"
    );
    let more = ("91234 56789", Some("Wife"));
    assert_eq!(line(&[first, more, more]).unwrap(), "98765 43210 (+2)");
    assert_eq!(tel_href("+91-98765 (43210)"), "tel:+919876543210");
  }

  #[test]
  fn month_and_balance_text() {
    let cx = &test_cx(Lang::En);
    let badge = |balance| balance_badge(cx, balance).map(|(text, _)| plain(text));
    assert_eq!(plain(short_month_label(cx, "2028-01 ")), "Jan 2028");
    assert_eq!(short_month_label(cx, "junk"), "junk");
    assert_eq!(badge(0), None);
    assert_eq!(badge(1500).unwrap(), "₹1,500 due");
    assert_eq!(badge(-500).unwrap(), "₹500 credit");
  }
}

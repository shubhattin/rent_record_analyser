# AGENTS.md

Notes for anyone (human or agent) changing this repo. The README covers what
the app is and how to run it; this file covers conventions and quirks. The
sibling project `links_tool` uses the same stack and layout.

## Stack

- One Rust crate on [Topcoat](https://github.com/tokio-rs/topcoat) **0.12.1**
  (pinned). Topcoat's `main` has breaking changes since that release: read
  docs and source at the `v0.12.1` tag (or in `~/.cargo/registry`).
- SeaORM 2 on Postgres (`migration/` crate). The only migration is the initial
  schema; the old Drizzle migrations are void. It is idempotent (`IF NOT
  EXISTS`), so on a database created by the old app `up` only records it.
- Auth is the shared Better Auth server (`PUBLIC_BETTER_AUTH_URL`, repo
  `my_auth`): no user/session tables here.
- No JS/TS, no axum, with two exceptions (served as Topcoat assets), for what
  the runtime expressions can't express: `assets/pwa.js` handles the PWA
  install prompt (`beforeinstallprompt`, the iOS steps dialog), and
  `assets/cropper.js` handles the photo/document cropper and live camera capture
  on `/rooms` (`getUserMedia` preview + flip/snap/retake with mobile `capture`
  fallback, file reading, canvas crop/rotate/resize, WebP encoding, upload). `public/manifest.json`
  and the icons are served by Vercel's CDN, not by the local dev server. Rust toolchain pinned in `rust-toolchain.toml`.

## Where things go

- `src/app.rs` + `src/app/`: the module tree **is** the URL tree
  (`module_router!()`): `/` (ledger, `?tab=`), `/rooms` (rooms and renters,
  `?view=&room=&renter=`), `/login`, `/users` (admins only), and `/audit`
  (admins only, `?entity=`). Invalid query params redirect to the default view.
- `src/views/`: page bodies, their **shards** and procedures (`home`,
  `overview` (Monthly tab + summary tiles), `records_table`, `charts`,
  `add_record`, `users` (the `/users` page, linked from the account menu),
  `audit` (admin-only `/audit` page), `rooms` (the `/rooms` page: `plan`,
  `room_panel`, `renters`, `renter_panel`, `activity`, `widgets`)).
- `src/features/`: server logic with no markup (`auth`, `permissions`, `records`,
  `rooms`, `billing`, `audit`, `floor_plan`, `theme`, `lang`), the form
  `#[route]`s and the upload routes (`uploads`).
- `l10n/{en,hi}/`: all interface text, see "Languages".
- `src/entities/`: SeaORM models. `src/utils/`: env config, DB pool and
  query helpers (`db`: `by_id`, `db_error`, `now`), R2 storage (`storage`).
- `src/components/`: Topcoat UI components (`topcoat ui add`, tracked in
  `components.toml`) plus app ones (`app_header`, `account_menu`, `auth_screens`, `charts`,
  `toast`, `empty`, `form_dialog`, `segments`).

## Access

- `features::auth::current_viewer` = auth-server user + `Access`: `Admin`
  (auth role `admin`), else the `user_permissions` row (`adder` / `viewer`),
  else no access (`/` redirects to `/login`, which shows "No access").
- Admins manage `user_permissions` on `/users` ("Manage users" in the account
  menu): change a role (`adder` /
  `viewer` / `none`; `none` is just a text value, no schema change: access
  revoked, row kept), grant/revoke `can_withhold` on individual `adder` rows
  (resets to `false` when role changes away from `adder`), remove a row, or add
  a user found through the auth server's admin-only `POST /api/users/search` (it
  never returns admins and takes the listed ids as `exclude`). The rent app
  needs that `my_auth` route deployed.
- Shards and procedures have their own endpoints and skip page guards:
  **every shard calls `require_access`, every procedure `require_adder`,
  `require_withholder`, or `require_admin`.**
- Withheld / held rent (`collector_holds`, `features::holds`, `views::holds`):
  separate from renter balances (`rent_data`), tracks collected rent kept back
  (`held`) or handed over (`settled`). Admins and adders granted `can_withhold`
  can record `held` entries (`require_withholder`; non-admins are locked to
  their own `user_id` and cannot record `settled` handovers — only admins
  confirm handovers). Admins and viewers see all collectors' held totals (and
  the Collection & backlog card in Trends); authorized adders see only their own
  entries; other adders see nothing. Permanent deletes are admin-only.
- Non-admin additions are rent only, must be linked to a renter
  (`rent_data.renter_id`), and get a `verification_requests` row; admins approve
  them from the Records tab. Admins may still enter bare (`renter_id IS NULL`)
  rent records or electricity records.
- Adders can edit renter-linked rent records **they added themselves**
  (`rent_data.user_id`; Records tab menu, `records::update` with
  `is_admin = false`): an approved record they change gets a
  `verification_requests` row again (`kind = 'edit'`, `previous` = the approved
  values as a `records::Snapshot`, `requested_by`; the dialog warns first);
  pending ones stay pending with their request untouched. New adder payments get
  `kind = 'new'`. Electricity records, type changes, and unlinked/bare
  (`renter_id IS NULL`) records are admin only. Admin edits keep the approval
  status.
- The Approve dialog compares a pending edit with `previous` (before → now) and
  has a small "Reject…" link to a danger dialog with an "I understand" box (also
  checked by the procedure). `records::reject` (admin only) deletes a `new`
  payment, or puts back `previous` on an `edit` and marks it approved; logged as
  `record.reject`.
- Every write across payments, rooms, renters, stays, rent changes, adjustments,
  documents/files, and permissions writes a structured JSONB row to
  `audit_logs` in the same transaction (`features::audit::record`). Viewing
  `/audit` is admin-only (`require_admin`).
- The Records tab filters by type and by approval (`records::Status`).

## Rooms and renters (`/rooms`)

- Room codes are the floor digit + the floor-indexed number (`01`–`07` ground,
  `11`–`16` first; `012` would be ground-floor room 12). Rooms are seeded by
  the `m20261224000000_rooms_renters` migration; 11 and 16 start not rentable.
- Only rooms live in the database. Bathrooms, kitchen, puja room, stairs etc.
  exist only in the drawing, `features/floor_plan.rs` (feet from each floor's
  top-left corner; drafted in an external drag/resize editor).
- Stays (`tenancies`): `start_date = NULL` means since before records,
  `end_date = NULL` still living there. Billing uses `monthly_rent` (required,
  `>= 0`; rooms also have an optional `default_rent` template),
  `billing_start_month`, and `billing_end_month`. Renters carry a signed
  `opening_balance` (बकाया `> 0`, advance `< 0`). Permanent hikes live in
  `tenancy_rent_changes`; one-off monthly overrides and signed non-cash
  adjustments (`+` extra / `-` waiver or write-off) live in `renter_adjustments`.
  `features::billing` derives per-renter ledgers and balances purely from these.
- Phone numbers (`renter_phones`): up to 10 per renter, each with an optional label;
  at most one `is_primary` (partial unique index). `renters.phone` is a copy of the
  primary one (`None` without phones), so never write it alone: lock the renter,
  demote the old primary before setting a new one, then call `sync_primary_phone`
  (which promotes the earliest number if none is primary). "Edit details" edits the
  primary number. Adders can remove numbers too, and they don't block deleting a
  renter: they go along with the profile.
- Deleting a renter is admin-only (`require_admin`) and blocked at both DB
  (`ON DELETE RESTRICT` on `tenancies`, `rent_data`, `renter_adjustments`) and
  backend levels whenever the renter has any stay, payment, adjustment,
  document, file, or non-zero opening balance. Permanent deletes of stays,
  rent changes, adjustments, documents, and files are also admin-only.
- Everyone with access sees the page (documents included); admins and adders
  manage it (`require_adder` for adding/editing/uploads; `require_admin`
  for permanent deletes). Every write adds a `room_activity` row and a structured
  `audit_logs` JSONB entry in the same transaction.
- Files: `POST /api/rooms/upload?renter=<id>[&document=<id>]` takes the raw
  file already cropped/resized/encoded by `assets/cropper.js` (converts
  browser-decodable images to WebP primary with JPEG/PNG fallback; PDFs as-is;
  4 MB max, server magic-byte checked for WebP, JPEG, PNG, and PDF). Objects go to the R2
  bucket under `rent_record/`; `GET /api/rooms/files/<id>` redirects to a
  15-minute presigned URL. Deleting rows deletes their objects.
- After an upload, `cropper.js` clicks the hidden `#rooms-refresh` button (its
  `value` = the server message), which shows a toast and bumps `version`.

## Languages (English, Hindi, Sanskrit)

- Topcoat's built-in Fluent support (`l10n-fluent`). `messages!` in `src/lib.rs`
  compiles `l10n/{en,hi,sa}/**/*.ftl` into the binary; the browser only gets finished
  text. All languages have the same files and keys (a test compares them). Keys
  are snake_case and unique per language; reuse a message with `{ other_id }`.
- **No interface text in Rust or JS.** `t!(key, arg)` in `view!` (text and
  attributes); `tr!(cx, key, …)` gives a `String` for `&str` props, captured
  values and dialogs' `ok` / `failed` toasts (hoist it into a `let`); `msg!(key, …)`
  makes a `Msg` in `features/`, translated where it is shown (`shown(cx, result)` in
  procedures, `.text(cx)`). `assets/cropper.js` reads its texts from
  `data-texts` on the dialog.
- Fluent wraps variables in invisible isolation marks. `tr!` and `Msg` strip them
  (searches would fail on them); a bare `t!` in a view keeps them. Pass years and
  amounts as text (`inr()`), or they are grouped like numbers.
- A sentence around markup or a signal is split into attributes (`.before`,
  `.after`); significant spaces at its ends are written `{ " " }`.
- The language is the browser-readable, host-only `lang` cookie (`en` / `hi` / `sa`;
  anything else is reset to `en`), read by `features::lang::layer`. That layer is
  registered at `/` **before** `CookieLayer`, so it runs inside it.
- `lang_menu` writes the cookie, then sets a signal the server reads: a page
  rerun, which re-renders in place and keeps signals and typed text.
- Stored text stays English: `room_activity` and `audit_logs` summaries use the
  English helpers in `features::records` (`month_label`, `date_label`, …); pages use
  the ones in `features::lang`.
- Hindi: prefer pure tatsam-based Hindi and avoid Persian/Arabic words. Latin digits, anusvara spelling, "Rent Record" as is.
- Sanskrit (`l10n/sa/`): use pañcamākṣara (not anusvāra before sparśa consonants), proper internal and external sandhi (keep short natural joins, avoid overly long merged strings), Latin digits, "Rent Record" as is.
- New `.ftl` files need `topcoat dev` or a touched source file to be picked up.

## Data flow

- Sections that show records are shards (`summary_tiles`, `overview_panel`,
  `records_panel`, `trends_panel`; on `/rooms`: `rooms_summary`, `rooms_plan`,
  `rooms_table`, `room_panel`, `renters_list`, `renter_panel`,
  `activity_panel`). Each reads `version`; after a write the
  browser bumps it and every shard re-renders on the server. "Show more",
  filters and chart ranges are signals read inside the shard, so they re-render
  only that shard. Values read from signals are client input: clamp them.
- Validation is server-side only (`records::RecordInput::validate`);
  procedures return `Result<Result<T, String>>` and dialogs show the inner `Err`.
- Dialogs: use `components::form_dialog` (forms, and confirmations with
  `alert: true`) with the `submit!` macro as the button's handler (busy state,
  toast, `version` bump, error line). `dialog_frame` is the bare dialog;
  `record_dialog` the two-step one for adding and editing records.
- Writes in `features/rooms.rs` go through `Write`: `begin`, the queries on
  `w.txn`, then `finish`, which logs to `room_activity` and commits.
- Totals: electricity counts negatively (bills paid out of the rent).
- Charts are plain HTML/CSS bars (`components/charts.rs`), one measure per
  chart.

## Styling

- `styles.css` is the tweakcn **Solar Dusk** theme (shadcn tokens). Don't
  overwrite it with `topcoat ui init` / `update --theme`. Dark tokens exist
  twice (`.dark` and the `prefers-color-scheme` block); keep them in sync.
- Focus styles on the registry components were changed to shadcn's
  (`focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50`);
  re-apply after `topcoat ui update`.
- **Never put a transform on an ancestor of a dialog**: it becomes the
  containing block of the `position: fixed` overlay. Use `fade-in` there.
- **No stacking context around dialogs either**: `position: sticky`, a
  `z-index` on a positioned ancestor, `opacity`/`filter`/`backdrop-filter`, or
  an animation that keeps applying after it ends. The dialog's `z-50` would then
  only count inside that ancestor, so the sticky header or a positioned sibling
  (e.g. the selected room on the plan, `z-10`) is drawn over it. `rise` and
  `fade-in` use fill mode `backwards` for this reason.

## Commands

```sh
PORT=5780 topcoat dev --bin main     # dev server with reload
cargo test --workspace
cargo clippy --workspace --all-targets
topcoat l10n check --bin main        # every t! message exists in en and hi
topcoat fmt --rustfmt                # the formatter (see below)
./build.sh                           # reproduce the Vercel artifacts
cargo run -p migration -- up         # apply migrations (PG_DATABASE_URL or -u)
```

## Formatting

- Use **`topcoat fmt --rustfmt`**: it runs rustfmt and then formats `view!`,
  `attributes!` and other macro bodies.
- Plain `cargo fmt` disagrees with it on macro bodies. Running `cargo fmt`
  after `topcoat fmt` undoes the macro formatting, so don't gate on
  `cargo fmt --check`.

## Runtime expressions (`$(…)`) quirks

The expression language is a typed subset of Rust, translated to JS. What bit
us (here and in tsc-links):

- **No `&&` / `||`.** Use nested `if`: `if a { b } else { false }`.
- **No `let _ = …`.** Only plain identifiers: `let _js = …`.
- **`raw!` as a statement needs a Rust fallback**, otherwise it lowers to
  `panic!()` and breaks the next statement: `let _js = raw!("js…", ());`.
- **Inside `raw!` JS, `${x}` is a runtime wrapper, not a JS value.** Strings:
  read with `${s}.toString()`, return a string as
  `new (${s}.constructor)(…)`. Events: the DOM event is `${e}.inner`.
- **`.read()` on a record's `bool`/integer field gives a reference** that
  won't type-check in conditions. Use `.get().field` for those.
- `String::contains` wants `&str`: write `hay.contains(query.trim())`.
- Every branch of an `if` must produce the same type; for text that differs
  by mode, render two `<span :hidden=…>` instead.
- **Create each signal with its own `signal(…)` line.** A signal's identity is its
  source location, so two created by one macro or helper call would be the same.
- Procedure errors can't be inspected in the browser, so procedures return
  `Result<Result<T, String>>` and the inner `Err` is the user-facing message.

## `view!` quirks

- Boolean attributes need a value: `required=""`, `disabled=""`.
- Temporaries passed to component props don't live long enough: hoist them
  into a `let` before `Ok(view! { … })`.
- `:value=$(sig.get())` sets the live value whenever the signal changes; plain
  `value=` is only a default.
- A `view! { … }` passed as a prop (`title`, `description`, `header`) moves what
  it uses: borrow it first with a `let x = &x;` inside the outer `view!`.
- **Never put a `display` utility (`flex`, `grid`, …) on a popover / dropdown
  panel's own `attrs`**: it overrides the browser's hidden state for closed
  `[popover]` elements, so the panel shows on every page load. Wrap the
  content in an inner `<div class="flex …">`.

## Auth and sessions

- The session cookie is on the parent domain (`.shubhattin.in`), so the app
  must be served from a subdomain of it (localhost in dev).
- Google is the only way to sign in (no passwords). `/api/auth/google` starts it
  on the auth server and returns to `/`, or to `/login?error=<code>`.
  `/api/auth/sign-out` is a form post relayed to the auth server (with this
  app's `Origin`); its `Set-Cookie` headers are passed back.
- A user's `username` is an optional leftover: show it only when there is one.
- The account popover (`components/account_menu.rs`) changes the user's own name
  and copies their name or photo from Google, through procedures that call the
  auth server (`auth::rename`, `auth::sync_google`) with the user's cookie. They
  must pass its `Set-Cookie` headers on, since the session cookie caches the name
  and photo. Afterwards the page reruns. When Google's permission has run out
  (`SyncError::SignInAgain`), the popover links to `/api/auth/google?consent=1`.
  "Account settings" opens the auth server's account page with a link back.
- Cookies can only be set before the response streams: in form routes and
  procedures, not in pages or shards.
- Display names for "Added by" come from the auth server's
  `/api/users/names` (cookie forwarded).

## Router quirks

- Routing misses reach layers as `Err(NotFoundError)`, not a 404 response,
  and only *pathless* layers see them: register them with
  `LayerFn::new(None::<&Path>, f)` (see `not_found` in `app.rs`).
- `query_params::<T>(cx)?` fails to compile in pages (the error borrows
  `cx`); `match` on it instead.

## Assets

- Tailwind CSS (compiled from `styles.css` by `build.rs`), the Topcoat runtime
  script and icons are Topcoat *assets*, served at `/_topcoat/assets/*` from a
  bundle directory (`manifest.toml` + content-hashed files), not embedded.
- `topcoat dev` / `topcoat asset bundle --bin main` write the bundle to
  `target/<profile>/assets/`; the Vercel function loads `dist/assets/`.
- A bundle must come from the same build as the binary that serves it.

## Deployment (Vercel)

- Pushes to `main` deploy production (GitHub integration), region `sin1`.
  `vercel deploy` makes a preview from the working tree.
- `build.sh` runs before Vercel's own `cargo build --release --bin vercel`. It
  builds the binary and runs `tools/asset-bundle` to write `dist/assets/`,
  which `includeFiles` ships with the function.
- `api/vercel.rs` adapts `Router::handle` to `vercel_runtime` directly and
  streams response bodies through a channel (Topcoat's body is `!Sync`). No
  axum.
- `vercel.json` needs an explicit `/` rewrite: `/:path*` does not match the
  root. Files in `public/` (`favicon.ico`, `robots.txt`) are served by the CDN
  before the rewrite.
- Sign-in only works on origins the auth server trusts (`*.shubhattin.in`,
  localhost in dev); Vercel preview URLs are not among them.

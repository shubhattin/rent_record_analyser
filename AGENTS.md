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
- No JS/TS, no axum, with one exception: `assets/pwa.js` (served as a Topcoat
  asset) handles the PWA install prompt (`beforeinstallprompt`, the iOS steps
  dialog), which the runtime expressions can't express. `public/manifest.json`
  and the icons are served by Vercel's CDN, not by the local dev server. Rust toolchain pinned in `rust-toolchain.toml`.

## Where things go

- `src/app.rs` + `src/app/`: the module tree **is** the URL tree
  (`module_router!()`): `/` (ledger), `/login` and `/users` (admins only). Keep page functions here.
- `src/views/`: page bodies, their **shards** and procedures (`home`,
  `overview` (Monthly tab + summary tiles), `records_table`, `charts`,
  `add_record`, `users` (the `/users` page, linked from the account menu)).
- `src/features/`: server logic with no markup (`auth`, `permissions`, `records`, `theme`)
  and the form `#[route]`s.
- `src/entities/`: SeaORM models. `src/utils/`: env config, DB pool.
- `src/components/`: Topcoat UI components (`topcoat ui add`, tracked in
  `components.toml`) plus app ones (`app_header`, `auth_screens`, `charts`,
  `toast`, `empty`).

## Access

- `features::auth::current_viewer` = auth-server user + `Access`: `Admin`
  (auth role `admin`), else the `user_permissions` row (`adder` / `viewer`),
  else no access (`/` redirects to `/login`, which shows "No access").
- Admins manage `user_permissions` on `/users` ("Manage users" in the account
  menu): change a role (`adder` /
  `viewer` / `none`; `none` is just a text value, no schema change: access
  revoked, row kept), remove a row, or add a user found through the auth
  server's admin-only `POST /api/users/search` (it never returns admins and
  takes the listed ids as `exclude`). The rent app needs that `my_auth` route
  deployed.
- Shards and procedures have their own endpoints and skip page guards:
  **every shard calls `require_access`, every procedure `require_adder` or
  `require_admin`.**
- Non-admin additions are rent only and get a `verification_requests` row;
  admins approve them from the Records tab.
- Adders can edit rent records (Records tab menu, `records::update` with
  `is_admin = false`): an approved record they change gets a
  `verification_requests` row again (the dialog warns first); pending ones stay
  pending. Electricity records and type changes are admin only. Admin edits keep
  the approval status.
- The Records tab filters by type and by approval (`records::Status`).

## Data flow

- Sections that show records are shards (`summary_tiles`, `overview_panel`,
  `records_panel`, `trends_panel`). Each reads `version`; after a write the
  browser bumps it and every shard re-renders on the server. "Show more",
  filters and chart ranges are signals read inside the shard, so they re-render
  only that shard. Values read from signals are client input: clamp them.
- Validation is server-side only (`records::RecordInput::validate`);
  procedures return `Result<Result<T, String>>` and dialogs show the inner `Err`.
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
- **Never put a transform on an ancestor of a dialog** (that includes the
  `rise` animation, whose end state is an identity transform): it becomes the
  containing block of the `position: fixed` overlay. Use `fade-in` there.

## Commands

```sh
PORT=5780 topcoat dev --bin main     # dev server with reload
cargo test --workspace
cargo clippy --workspace --all-targets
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
- Procedure errors can't be inspected in the browser, so procedures return
  `Result<Result<T, String>>` and the inner `Err` is the user-facing message.

## `view!` quirks

- Boolean attributes need a value: `required=""`, `disabled=""`.
- Temporaries passed to component props don't live long enough: hoist them
  into a `let` before `Ok(view! { … })`.
- `:value=$(sig.get())` sets the live value whenever the signal changes; plain
  `value=` is only a default.
- **Never put a `display` utility (`flex`, `grid`, …) on a popover / dropdown
  panel's own `attrs`**: it overrides the browser's hidden state for closed
  `[popover]` elements, so the panel shows on every page load. Wrap the
  content in an inner `<div class="flex …">`.

## Auth and sessions

- The session cookie is on the parent domain (`.shubhattin.in`), so the app
  must be served from a subdomain of it (localhost in dev).
- `/api/auth/sign-in` / `/api/auth/sign-out` are form posts relayed to the
  auth server (with this app's `Origin`); its `Set-Cookie` headers are passed
  back. Errors go to `/login?error=<code>`. `/api/auth/google` starts Google
  sign-in on the auth server and returns to `/`.
- Cookies can only be set before the response streams; only form routes set
  them.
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

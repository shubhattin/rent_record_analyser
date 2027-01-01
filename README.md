### A Simple Rent Record Analyser

A small rent ledger: rent payments and electricity bills, month-wise totals, a
record table and trends. One Rust app on [Topcoat](https://github.com/tokio-rs/topcoat)
(server-rendered pages, shards and procedures), [SeaORM](https://www.sea-ql.org/SeaORM/)
on PostgreSQL ([Neon](https://neon.tech/)), deployed on Vercel. No JavaScript or
TypeScript in the repo: the few browser interactions are Rust runtime expressions
that Topcoat compiles for the browser.

Sign-in is with Google, through the shared auth server (`PUBLIC_BETTER_AUTH_URL`,
repo `my_auth`). Access:

- **Admin** (auth-server role): everything, including edit, delete and approving records.
- **Adder** (`user_permissions.role = 'adder'`): view and add rent payments; they wait for approval.
- **Viewer** (`user_permissions.role = 'viewer'`): view only.

Everyone else is sent to `/login`.

**Rooms** (`/rooms`): an interactive floor plan of the house (occupied / vacant /
not for rent), a rooms table, renters with their photo and identity documents
(Aadhaar, PAN, voter ID, other; cropped and compressed to WebP in the browser,
stored privately on Cloudflare R2), stays with room transfers, and an activity
log of who changed what. Everyone with access can look; admins and adders manage.

#### Running locally

```sh
cp .env.example .env                     # PG_DATABASE_URL, PUBLIC_BETTER_AUTH_URL, S3_* (uploads)
cargo run -p migration -- up             # create / record the schema
PORT=5780 topcoat dev --bin main         # http://localhost:5780 (needs the topcoat CLI 0.12.1)
```

The auth server must be running (locally on `http://localhost:5199`).

#### Commands

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
topcoat fmt --rustfmt                    # formatter (formats view! bodies too)
./build.sh                               # what Vercel runs: release binary + dist/assets
cargo run -p migration -- -u "$PG_DATABASE_URL1" up   # migrate prod
```

<br/>

**_Older Version_**

- [SvelteKit](https://kit.svelte.dev/), Skeleton UI, tRPC and Drizzle :- [here](https://github.com/shubhattin/rent_record_analyser/tree/90e07a79959ca46a9697a632e0d04c3bc6b31ef6)
- [NextJS](https://nextjs.org/) and [Convex](https://www.convex.dev) :- [here](https://github.com/shubhattin/rent_record_analyser/tree/ede26e530677cb728e6f32dd30861aa71d01fac8)
- [Astro](https://astro.build/) and [PicoCSS](https://picocss.com/) :- [here](https://github.com/shubhattin/rent_record_analyser/tree/20a68708b098f1e0055195eaf57010939e46b312)
- [NextJS](https://nextjs.org/) and [PicoCSS](https://picocss.com/) :- [here](https://github.com/shubhattin/rent_record_analyser/tree/f4f274fcfd9165e6c4d7f36c7c9f93c1b4c09453)
- [FastAPI](https://fastapi.tiangolo.com/), [htmx](https://htmx.org/) and [PicoCSS](https://picocss.com/) :- [here](https://github.com/shubhattin/rent_record_analyser/tree/aaac76a7c653abd38f5bbe803cec8c1b50ef56b7)

- JWT + _Server Cookies_ for authentication. untill [this commit](https://github.com/shubhattin/rent_record_analyser/tree/d7a53fcb09c0aa19a634bbd75116d4a4646d9332)
- JWT + Client Cookies for authentication. untill [this commit](https://github.com/shubhattin/rent_record_analyser/tree/3658f44c943690a6db1d51c1915f10e2981fb78e)

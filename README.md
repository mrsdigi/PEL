# PEL — Rust + Web UI port

A cross-platform (Windows/macOS) replacement for the legacy C++Builder 6 application
"PEL Offline Browser". It runs as a local Rust server that serves a React web UI and
opens a system browser window.

## Build and run

```powershell
# from C:\rust\PEL
cd pel-web
npm install
npm run build
cd ..
cargo run --release -p pel-server
```

The server listens on `http://127.0.0.1:7878` and opens it in the default browser.
Set `PEL_PORT` to change the port and `PEL_NO_BROWSER=1` to suppress the browser.

For development, run `npm run dev` inside `pel-web` (Vite proxies `/api` to 7878).

## Workspace layout

| Crate | Purpose |
|---|---|
| `pel-core` | Domain models, exact legacy schema, repositories, business rules, golden tests |
| `pel-server` | Axum REST API, local DB session, recent-file record, CSV export, static SPA |
| `pel-cli` | `inspect` / `meta` commands for generated `.sdb` files |
| `pel-web` | React + TypeScript single-page UI (built into `pel-web/dist`) |

## Database compatibility rules

The generated `.sdb` files are **schema-immutable**. The application never issues
`CREATE`, `ALTER` or `DROP`; it only reads/writes rows in the existing 13 tables.
All SQL uses bound parameters. Column names, date formats (`YYYY-MM-DD`, OLE date
serials in `zregistry`), boolean literals (`True`/`False`, `t`, `f`, `true`/`false`)
and legacy arithmetic are preserved.

`ordhdr2`/`orditm2` are authoritative for the Order List and Back Order screens.
They include prior-year orders with outstanding back-order quantity; the order
editor uses `ordhdr`/`orditm`.

## Tests

```powershell
cargo test --workspace
```

Golden tests read the sample databases from `C:\rust\tmp` (or from the
`PEL_TEST_DBS` environment variable) and verify schema, metadata, carry-over
back orders, totals, analysis and A/R aging.

## Implemented features

- "Open database" dialog: browse local folders (drives/home/path entry) or pick a recent
  database; open/close local `.sdb`, read `system.db.*` metadata.
- Customers and items: filtered lists, read-only detail view (Close only), CSV export.
- Reference orders: list from `ordhdr2`, read-only detail from `ordhdr`/`orditm`
  with a lines table; API supports transactional header + lines save, delete,
  next-number generation.
- Order items and back orders (including carry-over prior-year orders), CSV export.
- Order analysis: customer and item tabs, discounted YTD aggregates, `custsale`
  prior-year columns, `** ALL **` totals row.
- Order item summary: customer list (code, name, YTD order) with a per-customer
  item detail table (item, description, order/shipped/back-order quantities).
- A/R aging with aging buckets, balance forward, post-dated cheques and comments.
- A/R history (invoices + payments).
- Sales orders are kept in a **separate local database** (`~/.pel/sales-orders.sqlite`),
  never in the head-office `.sdb` files; they can be exported as JSON documents.
- There is no settings page. `~/.pel/recent.json` only remembers recently opened
  databases for the Open dialog.

## Updates

The server checks GitHub Releases on startup and offers a **Check updates** button
in the header. When a newer `vX.Y.Z` tag is published, an **Install** button appears;
clicking it downloads the platform binary, verifies its SHA-256 against
`checksums.txt`, replaces the running executable and restarts the program.

Releases are built automatically by `.github/workflows/release.yml` when a `v*`
tag is pushed. To publish an update:

1. Bump the workspace version in `Cargo.toml` (`version = "X.Y.Z"`).
2. Commit and push the change.
3. Tag and push: `git tag vX.Y.Z && git push origin vX.Y.Z`.

The web UI is compiled into the server binary, so each release is a single executable.

## Remaining work

- Email sending (can be added later via the OS mail client).
- Printable report stylesheets / direct printing.
- Customer/item picker dialogs; the UI currently uses code text fields.

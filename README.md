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
| `pel-server` | Axum REST API, local DB session, settings, CSV export, static SPA |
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
  database; open/close local `.sdb`, read `system.db.*` metadata, cross-platform JSON settings.
- Customers and items: filtered lists, read-only detail view (Close only), CSV export.
- Reference orders: list from `ordhdr2`, read-only detail from `ordhdr`/`orditm`
  with a lines table; API supports transactional header + lines save, delete,
  next-number generation.
- Order items and back orders (including carry-over prior-year orders), CSV export.
- Order analysis: customer and item tabs, discounted YTD aggregates, `custsale`
  prior-year columns, `** ALL **` totals row.
- A/R aging with aging buckets, balance forward, post-dated cheques and comments.
- A/R history (invoices + payments).
- Sales orders are kept in a **separate local database** (`~/.pel/sales-orders.sqlite`),
  never in the head-office `.sdb` files; they can be exported as JSON documents.
- Settings (SQL logging flag; no SMTP settings are stored).

## Remaining work

- Email sending (no SMTP settings stored; can be added later via the OS mail client).
- Printable report stylesheets / direct printing.
- Configurable column visibility/width persistence in the UI (`settings.columns`
  is present in the config model but not yet exposed).
- Customer/item picker dialogs; the UI currently uses code text fields.
- SQL statement logging toggle (`settings.log_statements`) in the UI.

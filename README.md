# hemoglo-bin

A personal health-metrics backend written in Rust. Store blood-test results and other lab measurements in a PostgreSQL database, then query them for charting or analysis.

The project is built around one idea: **no schema migration should ever be required to track a new metric**. Whether you add glucose today and cortisol next year, the same generic table holds both.

---

## Table of Contents

1. [What it does](#what-it-does)
2. [Architecture](#architecture)
3. [Prerequisites](#prerequisites)
4. [Setup](#setup)
5. [HTTP API](#http-api)
6. [CLI](#cli)
7. [Frontend (Web App)](#frontend-web-app)
8. [MCP Server (Claude integration)](#mcp-server-claude-integration)
9. [Metric name normalisation](#metric-name-normalisation)
10. [Running tests](#running-tests)

---

## What it does

hemoglo-bin lets you:

- **Ingest** individual lab measurements (glucose, cholesterol, HbA1c, etc.) via HTTP, CLI, or Claude chat
- **Bulk-ingest** a full lab report in one request — useful when processing PDF results
- **Query** measurements by metric name, calendar year, or date range
- **Delete** erroneous entries by UUID
- **Summarise** what metrics are stored (for populating a chart picker)

Every measurement is stored with:

| Field | Type | Description |
|---|---|---|
| `id` | UUID | Auto-generated primary key |
| `metric_name` | text | Normalised name, e.g. `total_cholesterol` |
| `value` | float8 | Numeric reading |
| `unit` | text | Unit string, e.g. `mmol/L` |
| `recorded_at` | timestamptz | When the test was actually taken |
| `created_at` | timestamptz | When the row was inserted |

---

## Architecture

The codebase is one Cargo workspace with a library crate and three binaries that all call the same repository layer:

```
hemoglo-bin/
├── src/
│   ├── lib.rs            ← library crate (hemoglo_bin)
│   ├── models.rs         ← CreateMeasurement, Measurement, MeasurementFilters, ReferenceRange
│   ├── repository.rs     ← raw SQL: insert, list, delete, reference ranges
│   ├── errors.rs         ← AppError (Database / NotFound / BadRequest)
│   ├── handlers.rs       ← axum HTTP handlers (thin wrappers over repository)
│   ├── main.rs           ← binary: hemoglo-bin  (HTTP server on :3000)
│   └── bin/
│       ├── cli.rs        ← binary: hemoglo-cli  (terminal commands)
│       └── mcp_server.rs ← binary: hemoglo-mcp  (Claude MCP tools over stdio)
├── frontend/             ← SvelteKit web app (dev server on :5173)
│   ├── src/
│   │   ├── lib/
│   │   │   ├── api.ts           ← fetch wrappers for /api/*
│   │   │   ├── healthRegistry.ts← display names, units, colour thresholds
│   │   │   ├── transforms.ts    ← group measurements by metric
│   │   │   └── components/
│   │   │       ├── MetricCard.svelte ← card with sparkline + colour indicator
│   │   │       ├── Sparkline.svelte  ← LayerChart area chart
│   │   │       └── EmptyState.svelte ← shown when DB has no data
│   │   └── routes/
│   │       ├── +layout.svelte   ← global CSS / dark-mode class
│   │       ├── +page.ts         ← load(): fetchAllMeasurements + fetchRanges
│   │       └── +page.svelte     ← responsive metric card grid
│   └── vite.config.ts    ← proxies /api → http://localhost:3000
├── migrations/
│   └── 20260228223426_create_measurements.sql
└── docker-compose.yml    ← PostgreSQL 16 on localhost:5432
```

The three binaries are independent entry points to the same data; you can use all three simultaneously.

---

## Prerequisites

- **Rust** stable (1.80+) — install via [rustup](https://rustup.rs)
- **Node.js** 18+ — install via [nodejs.org](https://nodejs.org) (required for the frontend)
- **Docker Desktop** (or a local PostgreSQL 16+ instance)
- **sqlx-cli** for running migrations:
  ```bash
  cargo install sqlx-cli --no-default-features --features postgres
  ```

---

## Setup

### 1. Start the database

```bash
docker compose up -d
```

This launches PostgreSQL 16 on `localhost:5432` with:
- user: `hemoglo`
- password: `hemoglo`
- database: `hemoglo`

### 2. Configure the environment

The `.env` file is already present:

```
DATABASE_URL=postgres://hemoglo:hemoglo@localhost:5432/hemoglo
```

All three binaries read this file automatically via `dotenvy`.

### 3. Run migrations

```bash
sqlx migrate run
```

This creates the `measurements` table and indexes. You only need to run this once.

### 4. Build

```bash
cargo build --release
```

Binaries are placed in `target/release/`:
- `hemoglo-bin` — HTTP server
- `hemoglo-cli` — CLI tool
- `hemoglo-mcp` — MCP server for Claude

### 5. Install frontend dependencies

```bash
cd frontend && npm install
```

---

## HTTP API

Start the server:

```bash
cargo run --bin hemoglo-bin
# or: ./target/release/hemoglo-bin
```

The server binds to `0.0.0.0:3000`. All endpoints are under `/api/measurements`.

---

### POST /api/measurements — add one measurement

**Body fields:**

| Field | Type | Required | Notes |
|---|---|---|---|
| `metric_name` | string | yes | Normalised before storage (see below) |
| `value` | number | yes | Numeric reading |
| `unit` | string | yes | e.g. `"mmol/L"`, `"mg/dL"` |
| `recorded_at` | string | yes | ISO 8601 date or datetime |

```bash
curl -s -X POST http://localhost:3000/api/measurements \
  -H "Content-Type: application/json" \
  -d '{
    "metric_name": "glucose",
    "value": 5.4,
    "unit": "mmol/L",
    "recorded_at": "2025-03-15"
  }' | jq
```

```json
{
  "id": "a1b2c3d4-...",
  "metric_name": "glucose",
  "value": 5.4,
  "unit": "mmol/L",
  "recorded_at": "2025-03-15T00:00:00Z",
  "created_at": "2026-03-01T10:30:00Z"
}
```

Returns **201 Created**.

---

### POST /api/measurements/bulk — add multiple measurements

Send an array. All rows are inserted in a single transaction — if any row fails, none are saved.

```bash
curl -s -X POST http://localhost:3000/api/measurements/bulk \
  -H "Content-Type: application/json" \
  -d '[
    {"metric_name": "total_cholesterol", "value": 5.2, "unit": "mmol/L", "recorded_at": "2025-03-15"},
    {"metric_name": "hdl_cholesterol",   "value": 1.8, "unit": "mmol/L", "recorded_at": "2025-03-15"},
    {"metric_name": "ldl_cholesterol",   "value": 3.1, "unit": "mmol/L", "recorded_at": "2025-03-15"},
    {"metric_name": "triglycerides",     "value": 1.1, "unit": "mmol/L", "recorded_at": "2025-03-15"},
    {"metric_name": "hba1c",             "value": 5.6, "unit": "%",      "recorded_at": "2025-03-15"}
  ]' | jq
```

Returns **201 Created** with an array of the saved rows.

---

### GET /api/measurements — list measurements

All query parameters are optional. Without any, returns all measurements sorted by `recorded_at` ascending.

**Filter by metric name:**
```bash
curl "http://localhost:3000/api/measurements?name=glucose" | jq
```

**Filter by year:**
```bash
curl "http://localhost:3000/api/measurements?year=2025" | jq
```

**Filter by date range:**
```bash
curl "http://localhost:3000/api/measurements?start_date=2025-01-01&end_date=2025-12-31" | jq
```

**Combine filters:**
```bash
curl "http://localhost:3000/api/measurements?name=total_cholesterol&year=2025" | jq
```

Returns **200 OK** with a JSON array (may be empty).

---

### GET /api/measurements/summary — list all known metric names

Returns a sorted, deduplicated list of every `metric_name` currently in the database. Useful for populating a chart-type dropdown.

```bash
curl http://localhost:3000/api/measurements/summary | jq
```

```json
["glucose", "hba1c", "hdl_cholesterol", "ldl_cholesterol", "total_cholesterol", "triglycerides"]
```

---

### DELETE /api/measurements/:id — delete a measurement

Use the UUID returned when the row was created.

```bash
curl -X DELETE http://localhost:3000/api/measurements/a1b2c3d4-e5f6-7890-abcd-ef1234567890
```

Returns **204 No Content** on success, **404 Not Found** if the ID does not exist.

---

### POST /api/ranges — upsert a reference range

Creates or replaces the normal reference range for a metric. The frontend uses these to colour-code metric cards (green / amber / red).

**Body fields:**

| Field | Type | Required | Notes |
|---|---|---|---|
| `metric_name` | string | yes | Normalised before storage |
| `unit` | string | yes | e.g. `"mg/dL"` |
| `low` | number \| null | no | Lower bound; omit or `null` for open-ended above |
| `high` | number \| null | no | Upper bound; omit or `null` for open-ended below |

```bash
# "Total cholesterol should be < 200 mg/dL"
curl -s -X POST http://localhost:3000/api/ranges \
  -H "Content-Type: application/json" \
  -d '{"metric_name": "total_cholesterol", "unit": "mg/dL", "low": null, "high": 200}' | jq
```

Returns **200 OK** with the saved range row.

---

### GET /api/ranges — list all reference ranges

```bash
curl http://localhost:3000/api/ranges | jq
```

Returns **200 OK** with a JSON array sorted by `metric_name`.

---

### DELETE /api/ranges/:metric_name — delete a reference range

```bash
curl -X DELETE http://localhost:3000/api/ranges/total_cholesterol
```

Returns **204 No Content** on success, **404 Not Found** if no range exists for that metric.

---

## CLI

The CLI connects directly to PostgreSQL (no HTTP server needed).

```
hemoglo-cli <SUBCOMMAND>

Subcommands:
  add      Add a single measurement
  list     List measurements with optional filters
  delete   Delete a measurement by UUID
  summary  Print all unique metric names
```

### add

```bash
hemoglo-cli add \
  --name glucose \
  --value 5.4 \
  --unit mmol/L \
  --date 2025-03-15
```

```
╭──────────────────────────────────────┬─────────┬───────┬────────┬─────────────────────╮
│ ID                                   │ Metric  │ Value │ Unit   │ Recorded At         │
├──────────────────────────────────────┼─────────┼───────┼────────┼─────────────────────┤
│ a1b2c3d4-e5f6-7890-abcd-ef1234567890 │ glucose │ 5.4   │ mmol/L │ 2025-03-15 00:00:00 │
╰──────────────────────────────────────┴─────────┴───────┴────────┴─────────────────────╯
```

The `--date` flag accepts either `YYYY-MM-DD` or a full RFC 3339 datetime (`2025-03-15T09:30:00Z`). Plain dates are treated as midnight UTC.

### list

```bash
# All measurements
hemoglo-cli list

# By metric name
hemoglo-cli list --name glucose

# By year
hemoglo-cli list --year 2025

# By date range
hemoglo-cli list --start-date 2025-01-01 --end-date 2025-06-30

# Combine: name + year
hemoglo-cli list --name total_cholesterol --year 2025
```

Outputs an ASCII table. Prints `No measurements found.` if the result set is empty.

### delete

```bash
hemoglo-cli delete a1b2c3d4-e5f6-7890-abcd-ef1234567890
```

Prints `Deleted <uuid>` on success, or an error message if the ID does not exist.

### summary

```bash
hemoglo-cli summary
```

```
glucose
hba1c
hdl_cholesterol
ldl_cholesterol
total_cholesterol
triglycerides
```

One metric name per line, alphabetically sorted.

---

## Frontend (Web App)

The `frontend/` directory is a SvelteKit + Tailwind CSS + LayerChart app — an Apple Health-style dashboard that reads from the running backend.

> `frontend2/` is an earlier prototype with hard-coded sample data. Use `frontend/` for the live app.

### Development (recommended)

Requires the backend (`hemoglo-bin`) to be running first.

```bash
cd frontend
npm run dev
```

Opens at **http://localhost:5173**. The Vite dev server automatically proxies all `/api` requests to `http://localhost:3000`, so no CORS configuration is needed.

### Production build

```bash
cd frontend
npm run build
npm run preview   # serves the built output at http://localhost:4173
```

### What it shows

- A responsive grid of **Metric Cards**, one per metric in the database
- Each card shows: metric name, latest value, date of last test, and a **sparkline** (area chart) of the full history
- Values are colour-coded **green / amber / red** based on reference ranges stored in `/api/ranges`
- Dark mode toggle (persisted in `localStorage`)
- A beautiful empty state when the database has no data

---

## MCP Server (Claude integration)

`hemoglo-mcp` speaks the [Model Context Protocol](https://modelcontextprotocol.io) over stdio. This lets Claude Desktop (or Claude Code) read your stored metrics and — after showing you the data and asking for confirmation — save new measurements extracted from lab PDFs.

### How it works

1. You drag a PDF into a Claude chat
2. Claude extracts the measurements
3. Claude shows you the extracted data and **asks for your confirmation before saving**
4. You confirm, Claude calls `add_measurements_bulk`
5. All rows are inserted atomically

The confirmation step is enforced by the tool descriptions themselves — Claude is instructed to always ask before calling any write tool.

### Configure Claude Desktop

Edit `~/AppData/Roaming/Claude/claude_desktop_config.json` (Windows) or `~/Library/Application Support/Claude/claude_desktop_config.json` (macOS):

```json
{
  "mcpServers": {
    "hemoglo": {
      "command": "/home/vladonis/Documents/hemoglo-bin/target/release/hemoglo-mcp",
      "env": {
        "DATABASE_URL": "postgres://hemoglo:hemoglo@localhost:5432/hemoglo"
      }
    }
  }
}
```

Restart Claude Desktop. You should see `hemoglo` appear in the tools panel.

### Available tools

| Tool | What it does |
|---|---|
| `get_summary` | Returns all unique metric names stored in the database |
| `list_measurements` | Lists measurements — optionally filtered by `name`, `year`, `start_date`, `end_date` |
| `add_measurement` | Inserts a single measurement (always asks confirmation first) |
| `add_measurements_bulk` | Inserts multiple measurements atomically (always asks confirmation first) |
| `list_reference_ranges` | Returns all reference ranges (normal lab values) stored in the database |
| `upsert_reference_range` | Creates or replaces a reference range for a metric |

### Example conversations

**"What metrics do I have stored?"**

Claude calls `get_summary` and replies with the list of metric names.

---

**"Show me my cholesterol history"**

Claude calls `list_measurements` with `name: "total_cholesterol"` and presents the results as a table.

---

**"Here's my latest blood test [PDF attached] — save the results"**

Claude reads the PDF, extracts the values, then replies with something like:

> I found the following measurements in your lab report from 15 March 2025:
>
> | Metric | Value | Unit |
> |---|---|---|
> | Total cholesterol | 5.2 | mmol/L |
> | HDL cholesterol | 1.8 | mmol/L |
> | LDL cholesterol | 3.1 | mmol/L |
> | Triglycerides | 1.1 | mmol/L |
> | HbA1c | 5.6 | % |
>
> Shall I save these 5 measurements to the database?

After you confirm, Claude calls `add_measurements_bulk` and reports the saved IDs.

### Configure Claude Code

If you're using Claude Code (this CLI), add the server to your project settings:

```bash
# In your project directory
claude mcp add hemoglo -- /home/vladonis/Documents/hemoglo-bin/target/release/hemoglo-mcp
```

Then set the environment variable so the server can reach the database:

```bash
# Add to your shell profile, or prefix each claude invocation:
export DATABASE_URL=postgres://hemoglo:hemoglo@localhost:5432/hemoglo
```

---

## Metric name normalisation

All metric names go through the same normalisation pipeline before being stored or queried:

1. Trim leading/trailing whitespace
2. Lowercase all characters
3. Replace spaces and hyphens with underscores

Examples:

| Input | Stored as |
|---|---|
| `"Glucose"` | `glucose` |
| `"Blood-Pressure"` | `blood_pressure` |
| `"  Total Cholesterol  "` | `total_cholesterol` |
| `"HbA1c"` | `hba1c` |

This means you can type `"Blood Pressure"`, `"blood-pressure"`, or `"blood_pressure"` and they all map to the same time series. The same normalisation is applied to filter queries, so `?name=Blood-Pressure` and `?name=blood_pressure` return identical results.

---

## Running tests

```bash
cargo test
```

The test suite covers:
- Error type HTTP status mappings (`errors.rs`)
- Model serialisation and deserialisation (`models.rs`)
- Metric name normalisation — 7 cases including edge cases (`repository.rs`)
- Date parsing — RFC 3339, plain `YYYY-MM-DD`, midnight UTC interpretation, invalid inputs (`cli.rs`)
- `Measurement` → display row conversion (`cli.rs`)

All 22 tests are pure unit tests; no running database is required.

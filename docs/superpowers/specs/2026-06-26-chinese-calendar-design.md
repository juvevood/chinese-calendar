# Chinese Calendar (万年历) — Design Spec

**Date:** 2026-06-26
**Status:** Approved — pending implementation plan

## 1. Goal

A cross-platform desktop 万年历 application built in pure Rust with egui + eframe (immediate mode, GPU-accelerated). The app displays a Chinese calendar (公历 + 农历 + 节气), supports subscribing to or importing ICS calendar feeds (default: `https://yangh9.github.io/ChinaCalendar/calendar.ics`), and lets the user add per-day memo events. Cross-platform: Windows, macOS, Linux. All UI text in Simplified Chinese. ICS export is **out of scope**; cross-platform packaging (`.msi` / `.dmg` / `.AppImage` / `.deb`) is deferred.

## 2. Non-Goals

- ICS export of local memo events
- Notifications / reminders
- Multi-user / sync
- Mobile platforms
- Installer / signed binary distribution

## 3. Technology Choices

| Concern | Choice | Rationale |
|---|---|---|
| GUI framework | `egui` + `eframe` (immediate mode) | User-specified; fastest to ship, GPU-accelerated via wgpu |
| Database | `rusqlite` with `bundled` feature | User-selected; no system SQLite dependency, single static binary |
| ICS parsing | `icalendar` crate | User-selected; actively maintained, RFC 5545 coverage |
| Lunar / solar terms | `lunardate` crate | User-selected; computes 农历 + 节气 + 干支 |
| Date / time | `chrono` | Widely used; integrates with `rusqlite` and `lunardate` |
| HTTP fetch | `ureq` | Sync, no async runtime, simple error model |
| Serialization | `serde` + `serde_json` | For config and any internal JSON |
| Logging | `log` + `env_logger` | Standard; writes to `~/.local/share/chinese-calendar/app.log` |

No async runtime (tokio / async-std) is used. Network fetch is synchronous on a worker thread via `std::thread::spawn`; result is posted back to UI via `eframe::App::update`'s closure capture.

## 4. Project Layout

```
chinese-calendar/
├── Cargo.toml
├── README.md
├── docs/superpowers/specs/
└── src/
    ├── main.rs              # eframe entry, App construction, panic hook
    ├── app.rs               # App struct + update() + persistence wiring
    ├── error.rs             # AppError + Result alias
    ├── config.rs            # App paths + persisted config (JSON)
    ├── ui/
    │   ├── mod.rs           # Re-exports
    │   ├── month_view.rs    # Month grid component
    │   ├── day_view.rs      # Day list component
    │   ├── event_dialog.rs  # Create / edit memo dialog
    │   └── settings_panel.rs# Subscription management UI
    ├── data/
    │   ├── mod.rs           # Connection + init_schema + migrations
    │   ├── event.rs         # Event model + CRUD
    │   └── subscription.rs  # Subscription model + imported events
    ├── ics/
    │   ├── mod.rs
    │   ├── parser.rs        # ICS string -> Vec<ImportedEvent>
    │   └── fetcher.rs       # HTTP fetch + replace imported_events
    └── lunar.rs             # Thin wrapper over lunardate
```

## 5. Data Model

All dates are stored as `String` in ISO 8601 `YYYY-MM-DD` (local date, no timezone). Timestamps are `i64` Unix seconds.

### 5.1 Tables

```sql
CREATE TABLE events (
  id           INTEGER PRIMARY KEY AUTOINCREMENT,
  title        TEXT    NOT NULL,
  note         TEXT    NOT NULL DEFAULT '',
  date         TEXT    NOT NULL,            -- 'YYYY-MM-DD'
  repeat_kind  TEXT    NOT NULL DEFAULT 'none', -- 'none' | 'yearly' | 'monthly'
  created_at   INTEGER NOT NULL,
  updated_at   INTEGER NOT NULL
);
CREATE INDEX idx_events_date ON events(date);

CREATE TABLE subscriptions (
  id            INTEGER PRIMARY KEY AUTOINCREMENT,
  name          TEXT    NOT NULL,
  url           TEXT    NOT NULL,
  last_fetch_at INTEGER,
  etag          TEXT
);

CREATE TABLE imported_events (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  subscription_id INTEGER NOT NULL REFERENCES subscriptions(id) ON DELETE CASCADE,
  uid             TEXT    NOT NULL,
  summary         TEXT    NOT NULL DEFAULT '',
  description     TEXT    NOT NULL DEFAULT '',
  start_date      TEXT    NOT NULL,         -- 'YYYY-MM-DD'
  end_date        TEXT,                     -- exclusive end, nullable
  all_day         INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX idx_imported_events_date ON imported_events(start_date);
CREATE INDEX idx_imported_events_sub  ON imported_events(subscription_id);

CREATE TABLE config (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
```

### 5.2 CRUD Rules

- **events** — full CRUD exposed via `data::event::EventRepo`.
- **subscriptions** — create / list / delete. Default subscription (`ChinaCalendar`) seeded on first run.
- **imported_events** — replaced atomically per subscription on each fetch: `DELETE WHERE subscription_id = ?` then bulk insert parsed VEVENTs. Imported events are **read-only** in UI.
- **config** — key/value for `last_viewed_date`, `current_view` (`month` | `day`), etc.

## 6. Module Specs

### 6.1 `error.rs`

```rust
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("database error: {0}")]      Db(#[from] rusqlite::Error),
    #[error("network error: {0}")]      Http(#[from] ureq::Error),
    #[error("ics parse error: {0}")]    Ics(String),
    #[error("io error: {0}")]           Io(#[from] std::io::Error),
    #[error("config error: {0}")]       Config(String),
    #[error("invalid date: {0}")]       InvalidDate(String),
}
pub type Result<T> = std::result::Result<T, AppError>;
```

### 6.2 `config.rs`

Resolves OS-correct data directory:
- Linux: `~/.local/share/chinese-calendar/`
- macOS: `~/Library/Application Support/chinese-calendar/`
- Windows: `%APPDATA%\chinese-calendar\`

Files:
- `db.sqlite` — main database
- `config.json` — JSON-serialized `Config` struct
- `app.log` — env_logger output

Public API: `pub fn data_dir() -> PathBuf`, `pub fn load() -> Result<Config>`, `pub fn save(&self) -> Result<()>`.

### 6.3 `data/event.rs`

```rust
#[derive(Debug, Clone)]
pub struct Event {
    pub id: Option<i64>,
    pub title: String,
    pub note: String,
    pub date: NaiveDate,        // chrono
    pub repeat_kind: RepeatKind,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatKind { None, Yearly, Monthly }

pub struct EventRepo<'a> { conn: &'a Connection }

impl<'a> EventRepo<'a> {
    pub fn create(&self, e: &Event) -> Result<i64>;
    pub fn update(&self, e: &Event) -> Result<()>;
    pub fn delete(&self, id: i64) -> Result<()>;
    pub fn get(&self, id: i64) -> Result<Event>;
    pub fn list_for_month(&self, year: i32, month: u32) -> Result<Vec<Event>>;
}
```

`list_for_month` expands `RepeatKind::Yearly` and `RepeatKind::Monthly` events virtually for the queried month (no duplicate rows in DB).

### 6.4 `data/subscription.rs`

```rust
pub struct Subscription {
    pub id: Option<i64>,
    pub name: String,
    pub url: String,
    pub last_fetch_at: Option<i64>,
    pub etag: Option<String>,
}

pub struct ImportedEvent {
    pub uid: String,
    pub summary: String,
    pub description: String,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub all_day: bool,
}

pub struct SubscriptionRepo<'a> { conn: &'a Connection }

impl<'a> SubscriptionRepo<'a> {
    pub fn list(&self) -> Result<Vec<Subscription>>;
    pub fn create(&self, s: &Subscription) -> Result<i64>;
    pub fn delete(&self, id: i64) -> Result<()>;
    pub fn list_imported_for_month(&self, year: i32, month: u32) -> Result<Vec<ImportedEvent>>;
    pub fn replace_imported(&self, subscription_id: i64, events: &[ImportedEvent]) -> Result<usize>;
}
```

### 6.5 `ics/parser.rs`

```rust
pub fn parse_ics(text: &str) -> Result<Vec<ImportedEvent>>;
```

- Uses `icalendar::Calendar::from_str`.
- Iterates components, skips non-`VEVENT`.
- Skips events without a `DTSTART` with date value (logged as warning).
- Failures on individual events are logged and skipped (not fatal).

### 6.6 `ics/fetcher.rs`

```rust
pub trait HttpFetch {
    fn get(&self, url: &str, etag: Option<&str>) -> Result<HttpResponse>;
}

pub struct HttpResponse {
    pub body: String,
    pub etag: Option<String>,
    pub not_modified: bool,
}

pub struct FetchStats {
    pub total: usize,
    pub inserted: usize,
    pub skipped: usize,
    pub duration_ms: u64,
}

pub fn fetch_and_replace(
    http: Box<dyn HttpFetch>,
    conn: &Connection,
    sub_id: i64,
    url: &str,
    current_etag: Option<&str>,
) -> Result<FetchStats>;
```

Default `HttpFetch` impl uses `ureq`:
- HTTP GET `sub.url` with `If-None-Match: <etag>` header if present.
- Treats 304 as `not_modified = true`.
- Captures `ETag` response header.

`HttpFetch` is an object-safe trait so concrete impls can be boxed and moved to a worker thread (`Send + 'static` bound required by `std::thread::spawn`).

Algorithm:
1. `http.get(url, current_etag)`.
2. If `not_modified` → update `subscriptions.last_fetch_at` only, return zeroed stats.
3. `parse_ics(&body)` → `Vec<ImportedEvent>`.
4. `SubscriptionRepo::replace_imported(sub_id, &events)` → `inserted`.
5. Update subscription `etag` + `last_fetch_at`.

Called from `App` on a `std::thread::spawn`; posts `FetchStats` back via `std::sync::mpsc::Sender<AppMessage>`. Tests use a stub `HttpFetch` that returns a canned body.

### 6.7 `lunar.rs`

```rust
pub struct LunarInfo {
    pub lunar_year: i32,
    pub lunar_month: u32,
    pub lunar_day: u32,
    pub is_leap_month: bool,
    pub ganzhi_year: String,    // e.g. "甲辰"
    pub solar_term: Option<String>, // e.g. "春分" if today is a jieqi
}

pub fn lunar_for_date(d: NaiveDate) -> LunarInfo;
```

Wraps `lunardate::LunarDate::from_naivedate` (or equivalent in current `lunardate` API); isolates the dependency so it can be swapped or stubbed in tests.

### 6.8 UI Modules

`ui/month_view.rs`:
- Renders 7-column grid, 6 rows.
- Top-left of each cell: solar day number.
- Below it: `lunar_day` if it's 初一 / 三十 / a 节气日, else omitted.
- Bottom: up to 2 event chips (本地备忘 = orange, 订阅事件 = blue), ellipsized.
- Click cell → sets `AppState.selected_date = cell.date`.

`ui/day_view.rs`:
- Header: selected date in `YYYY年M月D日` + 农历.
- Body: scrollable list of events for that date, grouped by source (本地 / 订阅).
- Footer: "新建备忘" button → opens `event_dialog` in create mode.

`ui/event_dialog.rs`:
- Fields: 标题 (text), 备注 (multiline text), 日期 (date picker via `egui_extras::DatePicker` if available, else manual YYYY-MM-DD input), 重复 (radio: 无 / 每年 / 每月).
- Buttons: 保存 / 取消 / 删除 (edit mode only).
- Modal `egui::Window` with `resizable = false`.

`ui/settings_panel.rs`:
- Side panel (toggled from menu) listing subscriptions: name, URL, last fetch time, [立即刷新] [删除] buttons.
- Bottom: [+ 添加订阅] form (name + URL).

All UI text is Simplified Chinese.

## 7. Application Lifecycle

### 7.1 Startup

1. Resolve data dir, create if missing.
2. Init env_logger writing to `<data_dir>/app.log`.
3. Open / migrate SQLite (`data::init_schema`).
4. Seed default subscription if `subscriptions` is empty: name `中国节假日`, url `https://yangh9.github.io/ChinaCalendar/calendar.ics`.
5. Load `Config` (last viewed date, current view).
6. Build `App`, return to eframe.

### 7.2 First-Run Behavior

- Trigger a non-blocking fetch of the default subscription on startup. Show "正在同步…" indicator in status bar; result posted via channel and reflected in UI on next frame.

### 7.3 Manual Refresh

- Settings panel [立即刷新] → spawn thread → show "正在同步…" → update on completion.

### 7.4 Shutdown

- eframe calls `App::on_exit` (if implemented) — save `Config` to disk before window closes.

### 7.5 Threading Model

```
┌─────────────────┐  mpsc::Sender<AppMessage>   ┌──────────────────┐
│  UI thread      │ ──────────────────────────► │  worker thread   │
│  (eframe)       │ ◄────────────────────────── │  (fetch_and_     │
│                 │   AppMessage::FetchResult   │   replace)       │
└─────────────────┘                             └──────────────────┘
```

`App` owns the `Sender`. Worker owns a `Box<dyn HttpFetch>`, `Connection` (opened in `open_read_only`? no — owned clone via `Connection::open(path)` again; SQLite handles cross-thread), and the `Subscription` row. On completion, posts `AppMessage::FetchResult { sub_id, stats, error }`. UI drains the channel at the top of `update()` via `try_recv`. `App` is `!Send` (eframe requirement) — the Sender is `Send` but the Receiver stays on the UI thread.

## 8. Error Handling

| Failure | Behavior |
|---|---|
| Network timeout / DNS / non-2xx | Status bar: `订阅 "<name>" 同步失败: <原因>` (red); no UI block |
| ICS parse error (whole feed) | Same as network error |
| ICS parse error (single event) | Log + skip event, continue with rest |
| DB error | Modal dialog with error message; persist to log; app continues |
| File I/O (config dir) | Modal dialog; app continues with defaults |

## 9. Testing

### 9.1 Unit Tests

- `lunar`: known dates → expected lunar info (fixture table: 2025-01-29 → 农历正月初一; 2025-03-20 → 春分).
- `ics::parser`: inline fixture ICS strings → expected `ImportedEvent` lists, including: all-day event, multi-day event, event without SUMMARY (skipped or default), event with invalid DTSTART (skipped).
- `data::event`: `RepeatKind::Yearly` expansion for query month; `RepeatKind::Monthly` overflow into next year.

### 9.2 Integration Tests

- Use `tempfile::tempdir()` for ephemeral SQLite.
- `event_repo_crud`: create → list → update → delete round trip.
- `subscription_refresh_replaces`: insert imported events → call `fetch_and_replace` with a stub `HttpFetch` returning a canned ICS body → verify replacement (not append) and that the original subscription's `etag` is updated.
- `subscription_not_modified`: stub `HttpFetch` returns `not_modified = true` → verify imported events untouched and `last_fetch_at` updated.

### 9.3 Manual Tests

- Launch on Windows / macOS / Linux; verify window opens.
- Add a memo; verify it appears on correct date in month and day views.
- Subscribe to ChinaCalendar URL; verify holidays appear on correct dates.
- Edit / delete a memo; verify persistence across restart.
- Click date in month view → day view shows correct events.

UI rendering itself is **not** automated (egui immediate-mode test cost is high); manual verification per release.

## 10. Dependencies (Cargo.toml)

```toml
[package]
name = "chinese-calendar"
version = "0.1.0"
edition = "2021"

[dependencies]
eframe = "0.29"
egui = "0.29"
egui-extras = "0.29"
rusqlite = { version = "0.32", features = ["bundled"] }
chrono = { version = "0.4", features = ["serde"] }
icalendar = "0.7"
lunardate = "0.2"
ureq = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "1"
log = "0.4"
env_logger = "0.11"
dirs = "5"

[dev-dependencies]
tempfile = "3"
```

Version numbers are pinned to ranges current at spec time and may be adjusted at implementation.

## 11. Open Questions / Deferred

- Cross-platform packaging (`.msi`, `.dmg`, `.AppImage`, `.deb`) — **deferred**.
- ICS export of memo events — **out of scope**.
- Notifications / reminders — **out of scope**.
- Multi-language UI — **out of scope** (Simplified Chinese only).

## 12. Success Criteria

- `cargo build --release` succeeds on Windows / macOS / Linux without system dependencies beyond a C compiler.
- App launches and shows current month with solar + lunar days.
- Adding / editing / deleting a memo persists across restart.
- Subscribing to the default ChinaCalendar URL populates holidays for the visible month within ~5 seconds.
- Manual refresh updates events.
- All unit + integration tests pass.
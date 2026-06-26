# Chinese Calendar Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a cross-platform Chinese calendar desktop app in pure Rust using egui + eframe, with ICS subscription (ChinaCalendar) and local per-day memo events.

**Architecture:** Immediate-mode GUI; single-process with one background worker thread for HTTP fetch. SQLite (rusqlite bundled) for persistence. Lunar / solar terms via `lunardate`. ICS via `icalendar` crate. Synchronous HTTP via `ureq` behind a `HttpFetch` trait so tests can stub it.

**Tech Stack:** Rust 2021, eframe 0.29, egui 0.29, egui-extras 0.29, rusqlite 0.32 (bundled), chrono 0.4, icalendar 0.7, lunardate 0.2, ureq 2, serde 1, serde_json 1, thiserror 1, log 0.4, env_logger 0.11, dirs 5, tempfile 3 (dev).

## Global Constraints

- All UI text is Simplified Chinese.
- All dates are stored as `YYYY-MM-DD` local strings in SQLite; timestamps are `i64` Unix seconds.
- No async runtime. Worker thread uses `std::thread::spawn` and an `mpsc::Sender<AppMessage>` to post back to the UI.
- `App` is `!Send` (eframe requirement). The `mpsc::Receiver` lives on the UI thread; the `Sender` is captured by worker threads.
- ICS export is **out of scope**. Cross-platform packaging is **out of scope**.
- Cross-platform: Windows, macOS, Linux — must `cargo build --release` without system deps beyond a C compiler (because `rusqlite` is `bundled`).
- Every commit must leave the tree compiling. `cargo check` must pass at the end of every task.

---

## File Structure

| File | Responsibility |
|---|---|
| `Cargo.toml` | Package manifest, dependencies |
| `README.md` | Build + run instructions, brief usage |
| `src/main.rs` | eframe entry; resolve data dir; init logger + DB; build `App` |
| `src/error.rs` | `AppError` enum + `Result` alias |
| `src/config.rs` | OS-correct data dir; load/save `Config` JSON |
| `src/data/mod.rs` | `Connection` + `init_schema` + seed default subscription |
| `src/data/event.rs` | `Event` model, `RepeatKind`, `EventRepo` CRUD + repeat expansion |
| `src/data/subscription.rs` | `Subscription` + `ImportedEvent` models, `SubscriptionRepo` |
| `src/ics/mod.rs` | Re-exports |
| `src/ics/parser.rs` | `parse_ics(text) -> Vec<ImportedEvent>` |
| `src/ics/fetcher.rs` | `HttpFetch` trait + default ureq impl + `fetch_and_replace` |
| `src/lunar.rs` | `lunar_for_date(NaiveDate) -> LunarInfo` wrapper |
| `src/app.rs` | `App` struct (eframe::App), `AppMessage`, threading, lifecycle |
| `src/ui/mod.rs` | Re-exports |
| `src/ui/month_view.rs` | Month grid component |
| `src/ui/day_view.rs` | Day list component |
| `src/ui/event_dialog.rs` | Create/edit memo modal |
| `src/ui/settings_panel.rs` | Subscription management side panel |
| `tests/event_repo.rs` | Integration: event CRUD |
| `tests/subscription_repo.rs` | Integration: subscription + fetch_and_replace |

---

## Task 1: Project scaffold + error type

**Files:**
- Create: `Cargo.toml`
- Create: `src/main.rs`
- Create: `src/lib.rs`
- Create: `src/error.rs`
- Create: `.gitignore`
- Create: `README.md`

**Interfaces:**
- Produces: `error::AppError`, `error::Result<T>`. `main.rs` calls `chinese_calendar::run()` (defined later in `app.rs`; for now a stub).

- [ ] **Step 1: Create `.gitignore`**

```gitignore
/target/
Cargo.lock
*.log
```

Note: We commit `Cargo.lock` for binaries; this app is a binary. Uncomment if changed. Leave commented for library-only.

- [ ] **Step 2: Create `Cargo.toml`**

```toml
[package]
name = "chinese-calendar"
version = "0.1.0"
edition = "2021"

[lib]
name = "chinese_calendar"
path = "src/lib.rs"

[[bin]]
name = "chinese-calendar"
path = "src/main.rs"

[dependencies]
eframe = "0.29"
egui = "0.29"
egui_extras = { version = "0.29", features = ["datepicker"] }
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

- [ ] **Step 3: Create `src/error.rs`**

```rust
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("network error: {0}")]
    Http(#[from] ureq::Error),
    #[error("ics parse error: {0}")]
    Ics(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("config error: {0}")]
    Config(String),
    #[error("invalid date: {0}")]
    InvalidDate(String),
}

pub type Result<T> = std::result::Result<T, AppError>;
```

- [ ] **Step 4: Create `src/lib.rs`**

```rust
pub mod error;

pub fn run() -> error::Result<()> {
    Ok(())
}
```

- [ ] **Step 5: Create `src/main.rs`**

```rust
fn main() -> chinese_calendar::error::Result<()> {
    chinese_calendar::run()
}
```

- [ ] **Step 6: Create minimal `README.md`**

```markdown
# Chinese Calendar (万年历)

Cross-platform 万年历 desktop app in pure Rust (egui + eframe).

## Build

```
cargo build --release
```

## Run

```
./target/release/chinese-calendar
```

Data is stored under the OS-specific data directory
(Linux: `~/.local/share/chinese-calendar/`,
 macOS: `~/Library/Application Support/chinese-calendar/`,
 Windows: `%APPDATA%\chinese-calendar\`).
```

- [ ] **Step 7: Verify it compiles**

Run: `cd /var/www/workspace/chinese-calendar && cargo check`
Expected: `Finished \`dev\` profile [unoptimized + debuginfo] target(s)` with no errors. Warnings about unused code are OK.

- [ ] **Step 8: Init git + commit**

```bash
cd /var/www/workspace/chinese-calendar
git init
git add .
git commit -m "feat: project scaffold with AppError and run() stub"
```

---

## Task 2: Config module (data dir + JSON config)

**Files:**
- Create: `src/config.rs`
- Modify: `src/lib.rs` (add `pub mod config;`)
- Create: `tests/config.rs`

**Interfaces:**
- Produces: `config::data_dir() -> PathBuf`, `config::Config` struct (fields `last_viewed_date: Option<NaiveDate>`, `current_view: ViewMode`), `config::load() -> Result<Config>`, `config::save(&Config) -> Result<()>`.

- [ ] **Step 1: Write the failing test `tests/config.rs`**

```rust
use chinese_calendar::config::{data_dir, Config, ViewMode};
use std::path::PathBuf;

#[test]
fn data_dir_is_under_app_name() {
    let dir = data_dir();
    let s = dir.to_string_lossy();
    assert!(s.contains("chinese-calendar"), "got: {}", s);
}

#[test]
fn default_config_round_trips_via_json() {
    let c = Config::default();
    let s = serde_json::to_string(&c).unwrap();
    let back: Config = serde_json::from_str(&s).unwrap();
    assert_eq!(back.current_view, ViewMode::Month);
    assert!(back.last_viewed_date.is_none());
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test config`
Expected: compile error (`config` module does not exist).

- [ ] **Step 3: Implement `src/config.rs`**

```rust
use crate::error::{AppError, Result};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewMode {
    Month,
    Day,
}

impl Default for ViewMode {
    fn default() -> Self {
        ViewMode::Month
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Config {
    pub last_viewed_date: Option<NaiveDate>,
    pub current_view: ViewMode,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            last_viewed_date: None,
            current_view: ViewMode::Month,
        }
    }
}

pub fn data_dir() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("chinese-calendar")
}

fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn load() -> Result<Config> {
    let path = config_path();
    if !path.exists() {
        return Ok(Config::default());
    }
    let text = fs::read_to_string(&path)?;
    let cfg: Config = serde_json::from_str(&text)
        .map_err(|e| AppError::Config(format!("parse {}: {}", path.display(), e)))?;
    Ok(cfg)
}

pub fn save(cfg: &Config) -> Result<()> {
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    let path = config_path();
    let text = serde_json::to_string_pretty(cfg)
        .map_err(|e| AppError::Config(format!("serialize: {}", e)))?;
    fs::write(&path, text)?;
    Ok(())
}
```

- [ ] **Step 4: Wire module in `src/lib.rs`**

Replace the entire contents of `src/lib.rs` with:

```rust
pub mod config;
pub mod error;

pub fn run() -> error::Result<()> {
    Ok(())
}
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test config`
Expected: 2 passed.

- [ ] **Step 6: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/config.rs src/lib.rs tests/config.rs
git commit -m "feat: config module with data_dir and JSON config"
```

---

## Task 3: Database init + schema

**Files:**
- Create: `src/data/mod.rs`
- Modify: `src/lib.rs` (add `pub mod data;`)
- Create: `tests/db_init.rs`

**Interfaces:**
- Produces: `data::init_schema(conn: &Connection) -> Result<()>`. Schema matches spec §5.1. Seeds default subscription if `subscriptions` is empty.

- [ ] **Step 1: Write the failing test `tests/db_init.rs`**

```rust
use chinese_calendar::data::init_schema;
use rusqlite::Connection;

#[test]
fn init_schema_creates_all_tables() {
    let conn = Connection::open_in_memory().unwrap();
    init_schema(&conn).unwrap();

    let names: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .filter_map(Result::ok)
        .collect();

    for t in ["config", "events", "imported_events", "subscriptions"] {
        assert!(names.contains(&t.to_string()), "missing table {} in {:?}", t, names);
    }
}

#[test]
fn init_schema_seeds_default_subscription() {
    let conn = Connection::open_in_memory().unwrap();
    init_schema(&conn).unwrap();
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM subscriptions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 1);
    let url: String = conn
        .query_row("SELECT url FROM subscriptions LIMIT 1", [], |r| r.get(0))
        .unwrap();
    assert!(url.contains("ChinaCalendar"));
}

#[test]
fn init_schema_is_idempotent() {
    let conn = Connection::open_in_memory().unwrap();
    init_schema(&conn).unwrap();
    init_schema(&conn).unwrap(); // must not fail
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM subscriptions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 1);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test db_init`
Expected: compile error (`data` module missing).

- [ ] **Step 3: Implement `src/data/mod.rs`**

```rust
use crate::error::Result;
use rusqlite::Connection;

pub fn init_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS events (
            id           INTEGER PRIMARY KEY AUTOINCREMENT,
            title        TEXT    NOT NULL,
            note         TEXT    NOT NULL DEFAULT '',
            date         TEXT    NOT NULL,
            repeat_kind  TEXT    NOT NULL DEFAULT 'none',
            created_at   INTEGER NOT NULL,
            updated_at   INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_events_date ON events(date);

        CREATE TABLE IF NOT EXISTS subscriptions (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            name          TEXT    NOT NULL,
            url           TEXT    NOT NULL,
            last_fetch_at INTEGER,
            etag          TEXT
        );

        CREATE TABLE IF NOT EXISTS imported_events (
            id              INTEGER PRIMARY KEY AUTOINCREMENT,
            subscription_id INTEGER NOT NULL REFERENCES subscriptions(id) ON DELETE CASCADE,
            uid             TEXT    NOT NULL,
            summary         TEXT    NOT NULL DEFAULT '',
            description     TEXT    NOT NULL DEFAULT '',
            start_date      TEXT    NOT NULL,
            end_date        TEXT,
            all_day         INTEGER NOT NULL DEFAULT 1
        );
        CREATE INDEX IF NOT EXISTS idx_imported_events_date ON imported_events(start_date);
        CREATE INDEX IF NOT EXISTS idx_imported_events_sub  ON imported_events(subscription_id);

        CREATE TABLE IF NOT EXISTS config (
            key   TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        "#,
    )?;

    let count: i64 = conn.query_row("SELECT COUNT(*) FROM subscriptions", [], |r| r.get(0))?;
    if count == 0 {
        let now = chrono::Utc::now().timestamp();
        conn.execute(
            "INSERT INTO subscriptions (name, url, last_fetch_at, etag) VALUES (?, ?, NULL, NULL)",
            rusqlite::params!["中国节假日", "https://yangh9.github.io/ChinaCalendar/calendar.ics"],
        )?;
        let _ = now;
    }

    Ok(())
}

pub mod event;
pub mod subscription;
```

- [ ] **Step 4: Add stub `src/data/event.rs` and `src/data/subscription.rs`** (so the mod compiles)

`src/data/event.rs`:
```rust
```

(empty file)

`src/data/subscription.rs`:
```rust
```

(empty file)

- [ ] **Step 5: Wire `pub mod data;` in `src/lib.rs`**

```rust
pub mod config;
pub mod data;
pub mod error;

pub fn run() -> error::Result<()> {
    Ok(())
}
```

- [ ] **Step 6: Run tests to verify they pass**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test db_init`
Expected: 3 passed.

- [ ] **Step 7: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/data tests/db_init.rs src/lib.rs
git commit -m "feat: schema initialization with default subscription seed"
```

---

## Task 4: Event model + CRUD

**Files:**
- Modify: `src/data/event.rs`
- Create: `tests/event_repo.rs`

**Interfaces:**
- Produces:
  - `data::event::Event { id: Option<i64>, title: String, note: String, date: NaiveDate, repeat_kind: RepeatKind, created_at: i64, updated_at: i64 }`
  - `data::event::RepeatKind { None, Yearly, Monthly }` (with `as_str()` + `from_str()`)
  - `data::event::EventRepo::create(&Event) -> Result<i64>`
  - `data::event::EventRepo::update(&Event) -> Result<()>`
  - `data::event::EventRepo::delete(id: i64) -> Result<()>`
  - `data::event::EventRepo::get(id: i64) -> Result<Event>`

- [ ] **Step 1: Write failing test `tests/event_repo.rs`**

```rust
use chinese_calendar::data::event::{Event, EventRepo, RepeatKind};
use chrono::NaiveDate;
use rusqlite::Connection;

fn fresh_conn() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    chinese_calendar::data::init_schema(&c).unwrap();
    c
}

fn sample(title: &str, date: &str) -> Event {
    let now = chrono::Utc::now().timestamp();
    Event {
        id: None,
        title: title.into(),
        note: String::new(),
        date: NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap(),
        repeat_kind: RepeatKind::None,
        created_at: now,
        updated_at: now,
    }
}

#[test]
fn create_then_get_round_trip() {
    let conn = fresh_conn();
    let repo = EventRepo::new(&conn);
    let mut e = sample("买菜", "2026-06-01");
    e.note = "顺路买牛奶".into();
    let id = repo.create(&e).unwrap();
    let back = repo.get(id).unwrap();
    assert_eq!(back.title, "买菜");
    assert_eq!(back.note, "顺路买牛奶");
    assert_eq!(back.date, NaiveDate::from_ymd_opt(2026, 6, 1).unwrap());
    assert_eq!(back.repeat_kind, RepeatKind::None);
}

#[test]
fn update_changes_fields() {
    let conn = fresh_conn();
    let repo = EventRepo::new(&conn);
    let mut e = sample("a", "2026-06-01");
    let id = repo.create(&e).unwrap();
    e.id = Some(id);
    e.title = "b".into();
    repo.update(&e).unwrap();
    assert_eq!(repo.get(id).unwrap().title, "b");
}

#[test]
fn delete_removes_row() {
    let conn = fresh_conn();
    let repo = EventRepo::new(&conn);
    let id = repo.create(&sample("a", "2026-06-01")).unwrap();
    repo.delete(id).unwrap();
    assert!(repo.get(id).is_err());
}

#[test]
fn repeat_kind_round_trip() {
    for k in [RepeatKind::None, RepeatKind::Yearly, RepeatKind::Monthly] {
        assert_eq!(RepeatKind::from_str(k.as_str()).unwrap(), k);
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test event_repo`
Expected: compile error (`EventRepo` does not exist).

- [ ] **Step 3: Implement `src/data/event.rs`**

```rust
use crate::error::{AppError, Result};
use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, Row};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatKind {
    None,
    Yearly,
    Monthly,
}

impl RepeatKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            RepeatKind::None => "none",
            RepeatKind::Yearly => "yearly",
            RepeatKind::Monthly => "monthly",
        }
    }

    pub fn from_str(s: &str) -> Result<Self> {
        match s {
            "none" => Ok(RepeatKind::None),
            "yearly" => Ok(RepeatKind::Yearly),
            "monthly" => Ok(RepeatKind::Monthly),
            other => Err(AppError::Config(format!("invalid repeat_kind: {}", other))),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Event {
    pub id: Option<i64>,
    pub title: String,
    pub note: String,
    pub date: NaiveDate,
    pub repeat_kind: RepeatKind,
    pub created_at: i64,
    pub updated_at: i64,
}

fn row_to_event(row: &Row<'_>) -> rusqlite::Result<Event> {
    let date_s: String = row.get("date")?;
    let repeat_s: String = row.get("repeat_kind")?;
    let date = NaiveDate::parse_from_str(&date_s, "%Y-%m-%d")
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))?;
    Ok(Event {
        id: row.get("id")?,
        title: row.get("title")?,
        note: row.get("note")?,
        date,
        repeat_kind: RepeatKind::from_str(&repeat_s).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))
        })?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

pub struct EventRepo<'a> {
    conn: &'a Connection,
}

impl<'a> EventRepo<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn create(&self, e: &Event) -> Result<i64> {
        let now = chrono::Utc::now().timestamp();
        self.conn.execute(
            "INSERT INTO events (title, note, date, repeat_kind, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)",
            rusqlite::params![
                e.title,
                e.note,
                e.date.format("%Y-%m-%d").to_string(),
                e.repeat_kind.as_str(),
                now,
                now,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update(&self, e: &Event) -> Result<()> {
        let id = e.id.ok_or_else(|| AppError::Config("event.id required for update".into()))?;
        let now = chrono::Utc::now().timestamp();
        self.conn.execute(
            "UPDATE events SET title=?, note=?, date=?, repeat_kind=?, updated_at=? WHERE id=?",
            rusqlite::params![
                e.title,
                e.note,
                e.date.format("%Y-%m-%d").to_string(),
                e.repeat_kind.as_str(),
                now,
                id,
            ],
        )?;
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM events WHERE id = ?", rusqlite::params![id])?;
        Ok(())
    }

    pub fn get(&self, id: i64) -> Result<Event> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, title, note, date, repeat_kind, created_at, updated_at FROM events WHERE id = ?")?;
        let e = stmt
            .query_row(rusqlite::params![id], row_to_event)?
            .ok_or_else(|| AppError::Config(format!("event {} not found", id)))?;
        Ok(e)
    }
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test event_repo`
Expected: 4 passed.

- [ ] **Step 5: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/data/event.rs tests/event_repo.rs
git commit -m "feat: Event model + EventRepo CRUD"
```

---

## Task 5: Event repeat expansion (`list_for_month`)

**Files:**
- Modify: `src/data/event.rs`
- Modify: `tests/event_repo.rs`

**Interfaces:**
- Adds: `EventRepo::list_for_month(year: i32, month: u32) -> Result<Vec<Event>>`. Returns events that fall within `[year-month-01, next-month-01)`. For `RepeatKind::Yearly` and `RepeatKind::Monthly`, clones the stored event and overrides `date` with the in-month occurrence.

- [ ] **Step 1: Add failing tests**

Append to `tests/event_repo.rs`:

```rust
#[test]
fn list_for_month_includes_none_repeat_in_its_month() {
    let conn = fresh_conn();
    let repo = EventRepo::new(&conn);
    repo.create(&sample("a", "2026-06-15")).unwrap();
    let list = repo.list_for_month(2026, 6).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].title, "a");
}

#[test]
fn yearly_event_shows_in_every_year_same_month() {
    let conn = fresh_conn();
    let repo = EventRepo::new(&conn);
    let mut e = sample("生日", "2020-03-10");
    e.repeat_kind = RepeatKind::Yearly;
    let id = repo.create(&e).unwrap();
    let list = repo.list_for_month(2026, 3).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].title, "生日");
    assert_eq!(list[0].date, NaiveDate::from_ymd_opt(2026, 3, 10).unwrap());
    assert_eq!(list[0].id, Some(id)); // virtual clone preserves id
}

#[test]
fn monthly_event_shows_in_query_month_when_day_exists() {
    let conn = fresh_conn();
    let repo = EventRepo::new(&conn);
    let mut e = sample("发薪", "2026-01-15");
    e.repeat_kind = RepeatKind::Monthly;
    repo.create(&e).unwrap();
    let list = repo.list_for_month(2026, 7).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].date, NaiveDate::from_ymd_opt(2026, 7, 15).unwrap());
}

#[test]
fn monthly_event_skipped_when_day_does_not_exist_in_target_month() {
    let conn = fresh_conn();
    let repo = EventRepo::new(&conn);
    let mut e = sample("月末", "2026-01-31");
    e.repeat_kind = RepeatKind::Monthly;
    repo.create(&e).unwrap();
    let list = repo.list_for_month(2026, 2).unwrap(); // Feb has no 31
    assert!(list.is_empty());
}
```

- [ ] **Step 2: Run new tests to verify they fail**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test event_repo list_for_month yearly_event monthly_event`
Expected: compile error (`list_for_month` does not exist).

- [ ] **Step 3: Implement `list_for_month` in `src/data/event.rs`**

Add to `impl<'a> EventRepo<'a>`:

```rust
    pub fn list_for_month(&self, year: i32, month: u32) -> Result<Vec<Event>> {
        let month_start = NaiveDate::from_ymd_opt(year, month, 1)
            .ok_or_else(|| AppError::InvalidDate(format!("{}-{}", year, month)))?;
        let (next_year, next_month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
        let _next_month_start = NaiveDate::from_ymd_opt(next_year, next_month, 1)
            .ok_or_else(|| AppError::InvalidDate(format!("{}-{}", next_year, next_month)))?;

        let start_s = month_start.format("%Y-%m-%d").to_string();
        let end_s = _next_month_start.format("%Y-%m-%d").to_string();

        // Pull all events whose stored date is in this month, OR whose stored date is anywhere
        // (for repeat expansion). Cheap filter: load events whose stored date <= end and which
        // either have repeat_kind != 'none' OR fall in [start, end).
        let mut stmt = self.conn.prepare(
            "SELECT id, title, note, date, repeat_kind, created_at, updated_at
             FROM events
             WHERE date < ?1 AND (repeat_kind != 'none' OR date >= ?2)
             ORDER BY date",
        )?;
        let mut out = Vec::new();
        let rows = stmt.query_map(rusqlite::params![end_s, start_s], row_to_event)?;
        for row in rows {
            let mut e = row?;
            match e.repeat_kind {
                RepeatKind::None => out.push(e),
                RepeatKind::Yearly => {
                    let (y, m, d) = (e.date.year(), e.date.month(), e.date.day());
                    if m == month {
                        if let Some(occ) = NaiveDate::from_ymd_opt(year, m, d) {
                            e.date = occ;
                            out.push(e);
                        }
                    }
                }
                RepeatKind::Monthly => {
                    let d = e.date.day();
                    if let Some(occ) = NaiveDate::from_ymd_opt(year, month, d) {
                        e.date = occ;
                        out.push(e);
                    }
                }
            }
        }
        Ok(out)
    }
```

Add to imports at the top of the file:

```rust
use chrono::Datelike;
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test event_repo`
Expected: 8 passed.

- [ ] **Step 5: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/data/event.rs tests/event_repo.rs
git commit -m "feat: list_for_month with yearly/monthly repeat expansion"
```

---

## Task 6: Subscription + ImportedEvent repo

**Files:**
- Modify: `src/data/subscription.rs`
- Create: `tests/subscription_repo.rs`

**Interfaces:**
- Produces:
  - `data::subscription::Subscription { id, name, url, last_fetch_at, etag }`
  - `data::subscription::ImportedEvent { uid, summary, description, start_date: NaiveDate, end_date: Option<NaiveDate>, all_day: bool }`
  - `SubscriptionRepo::new(conn)`, `list() -> Result<Vec<Subscription>>`, `create(&Subscription) -> Result<i64>`, `delete(id: i64) -> Result<()>`, `replace_imported(sub_id: i64, events: &[ImportedEvent]) -> Result<usize>`, `list_imported_for_month(year, month) -> Result<Vec<ImportedEvent>>`

- [ ] **Step 1: Write failing test `tests/subscription_repo.rs`**

```rust
use chinese_calendar::data::subscription::{ImportedEvent, Subscription, SubscriptionRepo};
use chrono::NaiveDate;
use rusqlite::Connection;

fn fresh_conn() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    chinese_calendar::data::init_schema(&c).unwrap();
    c
}

fn ev(uid: &str, summary: &str, date: &str) -> ImportedEvent {
    ImportedEvent {
        uid: uid.into(),
        summary: summary.into(),
        description: String::new(),
        start_date: NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap(),
        end_date: None,
        all_day: true,
    }
}

#[test]
fn create_and_list_subscriptions() {
    let conn = fresh_conn();
    let repo = SubscriptionRepo::new(&conn);
    // default seed already inserted one; add another
    let id = repo
        .create(&Subscription {
            id: None,
            name: "extra".into(),
            url: "https://example.com/cal.ics".into(),
            last_fetch_at: None,
            etag: None,
        })
        .unwrap();
    let list = repo.list().unwrap();
    assert!(list.iter().any(|s| s.id == Some(id)));
}

#[test]
fn replace_imported_replaces_not_appends() {
    let conn = fresh_conn();
    let repo = SubscriptionRepo::new(&conn);
    let sub_id = repo.list().unwrap()[0].id.unwrap();
    repo.replace_imported(sub_id, &[ev("a", "A", "2026-06-01"), ev("b", "B", "2026-06-02")]).unwrap();
    repo.replace_imported(sub_id, &[ev("c", "C", "2026-06-03")]).unwrap();
    let all: Vec<ImportedEvent> = repo.list_imported_for_month(2026, 6).unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].summary, "C");
}

#[test]
fn delete_subscription_cascades_imported() {
    let conn = fresh_conn();
    let repo = SubscriptionRepo::new(&conn);
    let sub_id = repo.list().unwrap()[0].id.unwrap();
    repo.replace_imported(sub_id, &[ev("a", "A", "2026-06-01")]).unwrap();
    repo.delete(sub_id).unwrap();
    let all = repo.list_imported_for_month(2026, 6).unwrap();
    assert!(all.is_empty());
}

#[test]
fn list_imported_for_month_filters_by_year_and_month() {
    let conn = fresh_conn();
    let repo = SubscriptionRepo::new(&conn);
    let sub_id = repo.list().unwrap()[0].id.unwrap();
    repo.replace_imported(
        sub_id,
        &[
            ev("a", "A", "2026-05-31"),
            ev("b", "B", "2026-06-01"),
            ev("c", "C", "2026-06-30"),
            ev("d", "D", "2026-07-01"),
        ],
    )
    .unwrap();
    let june = repo.list_imported_for_month(2026, 6).unwrap();
    assert_eq!(june.len(), 2);
    let summaries: Vec<&str> = june.iter().map(|e| e.summary.as_str()).collect();
    assert!(summaries.contains(&"B"));
    assert!(summaries.contains(&"C"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test subscription_repo`
Expected: compile error (`Subscription`/`SubscriptionRepo` do not exist).

- [ ] **Step 3: Implement `src/data/subscription.rs`**

```rust
use crate::error::Result;
use chrono::NaiveDate;
use rusqlite::{Connection, Row};

#[derive(Debug, Clone)]
pub struct Subscription {
    pub id: Option<i64>,
    pub name: String,
    pub url: String,
    pub last_fetch_at: Option<i64>,
    pub etag: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ImportedEvent {
    pub uid: String,
    pub summary: String,
    pub description: String,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub all_day: bool,
}

fn row_to_sub(row: &Row<'_>) -> rusqlite::Result<Subscription> {
    Ok(Subscription {
        id: row.get("id")?,
        name: row.get("name")?,
        url: row.get("url")?,
        last_fetch_at: row.get("last_fetch_at")?,
        etag: row.get("etag")?,
    })
}

fn row_to_imported(row: &Row<'_>) -> rusqlite::Result<ImportedEvent> {
    let start_s: String = row.get("start_date")?;
    let end_s: Option<String> = row.get("end_date")?;
    let start = NaiveDate::parse_from_str(&start_s, "%Y-%m-%d").map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })?;
    let end = end_s
        .map(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d"))
        .transpose()
        .map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
        })?;
    let all_day: i64 = row.get("all_day")?;
    Ok(ImportedEvent {
        uid: row.get("uid")?,
        summary: row.get("summary")?,
        description: row.get("description")?,
        start_date: start,
        end_date: end,
        all_day: all_day != 0,
    })
}

pub struct SubscriptionRepo<'a> {
    conn: &'a Connection,
}

impl<'a> SubscriptionRepo<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn list(&self) -> Result<Vec<Subscription>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, url, last_fetch_at, etag FROM subscriptions ORDER BY id")?;
        let rows = stmt.query_map([], row_to_sub)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn create(&self, s: &Subscription) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO subscriptions (name, url, last_fetch_at, etag) VALUES (?, ?, ?, ?)",
            rusqlite::params![s.name, s.url, s.last_fetch_at, s.etag],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM subscriptions WHERE id = ?", rusqlite::params![id])?;
        Ok(())
    }

    pub fn update_fetch_meta(&self, id: i64, last_fetch_at: i64, etag: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE subscriptions SET last_fetch_at = ?, etag = ? WHERE id = ?",
            rusqlite::params![last_fetch_at, etag, id],
        )?;
        Ok(())
    }

    pub fn replace_imported(&self, sub_id: i64, events: &[ImportedEvent]) -> Result<usize> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM imported_events WHERE subscription_id = ?",
            rusqlite::params![sub_id],
        )?;
        let mut count = 0usize;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO imported_events
                 (subscription_id, uid, summary, description, start_date, end_date, all_day)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )?;
            for e in events {
                stmt.execute(rusqlite::params![
                    sub_id,
                    e.uid,
                    e.summary,
                    e.description,
                    e.start_date.format("%Y-%m-%d").to_string(),
                    e.end_date.map(|d| d.format("%Y-%m-%d").to_string()),
                    e.all_day as i64,
                ])?;
                count += 1;
            }
        }
        tx.commit()?;
        Ok(count)
    }

    pub fn list_imported_for_month(&self, year: i32, month: u32) -> Result<Vec<ImportedEvent>> {
        let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
        let start = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
        let end = NaiveDate::from_ymd_opt(ny, nm, 1).unwrap();
        let start_s = start.format("%Y-%m-%d").to_string();
        let end_s = end.format("%Y-%m-%d").to_string();
        let mut stmt = self.conn.prepare(
            "SELECT uid, summary, description, start_date, end_date, all_day
             FROM imported_events
             WHERE start_date >= ?1 AND start_date < ?2
             ORDER BY start_date, uid",
        )?;
        let rows = stmt.query_map(rusqlite::params![start_s, end_s], row_to_imported)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test subscription_repo`
Expected: 4 passed.

- [ ] **Step 5: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/data/subscription.rs tests/subscription_repo.rs
git commit -m "feat: Subscription + ImportedEvent repos with replace_imported"
```

---

## Task 7: ICS parser

**Files:**
- Modify: `src/ics/mod.rs`
- Modify: `src/ics/parser.rs`
- Create: `tests/ics_parser.rs`

**Interfaces:**
- Produces: `ics::parser::parse_ics(text: &str) -> Result<Vec<ImportedEvent>>`. Parses a RFC 5545 calendar string using `icalendar` crate.

- [ ] **Step 1: Write failing test `tests/ics_parser.rs`**

```rust
use chinese_calendar::ics::parser::parse_ics;
use chrono::NaiveDate;

fn basic_ics(events: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\n{events}END:VCALENDAR\r\n",
    )
}

fn ev(uid: &str, summary: &str, dtstart: &str) -> String {
    format!(
        "BEGIN:VEVENT\r\nUID:{uid}\r\nSUMMARY:{summary}\r\nDTSTART;VALUE=DATE:{dtstart}\r\nEND:VEVENT\r\n",
    )
}

#[test]
fn parses_single_all_day_event() {
    let ics = basic_ics(&ev("e1", "元旦", "20260101"));
    let out = parse_ics(&ics).unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].summary, "元旦");
    assert_eq!(out[0].start_date, NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    assert!(out[0].all_day);
}

#[test]
fn parses_multiple_events() {
    let ics = basic_ics(&format!(
        "{}{}",
        ev("e1", "A", "20260601"),
        ev("e2", "B", "20260602")
    ));
    let out = parse_ics(&ics).unwrap();
    assert_eq!(out.len(), 2);
}

#[test]
fn skips_event_without_dtstart() {
    let broken = "BEGIN:VEVENT\r\nUID:x\r\nSUMMARY:no dt\r\nEND:VEVENT\r\n";
    let ics = basic_ics(broken);
    let out = parse_ics(&ics).unwrap();
    assert_eq!(out.len(), 0);
}

#[test]
fn parses_event_with_dtend() {
    let e = "BEGIN:VEVENT\r\nUID:e1\r\nSUMMARY:range\r\nDTSTART;VALUE=DATE:20260601\r\nDTEND;VALUE=DATE:20260603\r\nEND:VEVENT\r\n";
    let ics = basic_ics(e);
    let out = parse_ics(&ics).unwrap();
    assert_eq!(out[0].end_date, Some(NaiveDate::from_ymd_opt(2026, 6, 3).unwrap()));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test ics_parser`
Expected: compile error (`ics` module missing).

- [ ] **Step 3: Create `src/ics/mod.rs`**

```rust
pub mod fetcher;
pub mod parser;
```

And create `src/ics/fetcher.rs` empty:

```rust
```

- [ ] **Step 4: Implement `src/ics/parser.rs`**

```rust
use crate::data::subscription::ImportedEvent;
use crate::error::{AppError, Result};
use chrono::NaiveDate;
use icalendar::{Component, DatePerhapsTime, EventLike, Property};

pub fn parse_ics(text: &str) -> Result<Vec<ImportedEvent>> {
    let cal = icalendar::Calendar::from_str(text)
        .map_err(|e| AppError::Ics(e.to_string()))?;

    let mut out = Vec::new();
    for comp in cal.components.iter() {
        if comp.name != "VEVENT" {
            continue;
        }
        let event = match icalendar::Event::from_component(comp) {
            Ok(ev) => ev,
            Err(e) => {
                log::warn!("skip event parse error: {}", e);
                continue;
            }
        };

        let dtstart = match event.get_start() {
            Some(d) => d,
            None => {
                log::warn!("skip event {}: no DTSTART", event.get_uid().unwrap_or_default());
                continue;
            }
        };

        let (start_date, all_day) = match dtstart {
            DatePerhapsTime::Date(d) => (d, true),
            DatePerhapsTime::DateTime(_) => {
                log::warn!("skip event {}: non-all-day not supported", event.get_uid().unwrap_or_default());
                continue;
            }
        };

        let end_date = match event.get_end() {
            Some(DatePerhapsTime::Date(d)) => Some(d),
            Some(DatePerhapsTime::DateTime(_)) => None,
            None => None,
        };

        let summary = event.get_summary().unwrap_or_default();
        let description = event.get_description().unwrap_or_default();
        let uid = event.get_uid().unwrap_or_default();

        out.push(ImportedEvent {
            uid,
            summary,
            description,
            start_date,
            end_date,
            all_day,
        });
    }
    Ok(out)
}
```

Note: if `icalendar` API differs in the chosen version (e.g. `Event::from_component` vs `icalendar::Event` struct field access), adapt the calls but keep the same external `parse_ics(text) -> Result<Vec<ImportedEvent>>` signature and the same skip rules.

- [ ] **Step 5: Wire module in `src/lib.rs`**

```rust
pub mod config;
pub mod data;
pub mod error;
pub mod ics;

pub fn run() -> error::Result<()> {
    Ok(())
}
```

- [ ] **Step 6: Run tests to verify they pass**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test ics_parser`
Expected: 4 passed. If API drift causes compile errors, consult the `icalendar` crate docs for the current version and adapt Step 4 to match.

- [ ] **Step 7: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/ics tests/ics_parser.rs src/lib.rs
git commit -m "feat: ICS parser using icalendar crate"
```

---

## Task 8: HTTP trait + fetcher

**Files:**
- Modify: `src/ics/fetcher.rs`
- Modify: `tests/subscription_repo.rs` (add fetch_and_replace integration tests)

**Interfaces:**
- Produces:
  - `ics::fetcher::HttpFetch` trait with `fn get(&self, url: &str, etag: Option<&str>) -> Result<HttpResponse>;`
  - `HttpResponse { body: String, etag: Option<String>, not_modified: bool }`
  - `FetchStats { total, inserted, skipped, duration_ms }`
  - `fetch_and_replace(http: Box<dyn HttpFetch>, conn: &Connection, sub_id, url, current_etag) -> Result<FetchStats>`
  - `UreqHttpFetch` default impl

- [ ] **Step 1: Add failing tests**

Append to `tests/subscription_repo.rs`:

```rust
use chinese_calendar::ics::fetcher::{fetch_and_replace, FetchStats, HttpFetch, HttpResponse};
use std::sync::Mutex;

struct StubHttp {
    body: String,
    etag: Option<String>,
    not_modified: bool,
    seen_etag: Mutex<Option<String>>,
}

impl HttpFetch for StubHttp {
    fn get(&self, _url: &str, etag: Option<&str>) -> chinese_calendar::error::Result<HttpResponse> {
        *self.seen_etag.lock().unwrap() = etag.map(|s| s.to_string());
        Ok(HttpResponse {
            body: self.body.clone(),
            etag: self.etag.clone(),
            not_modified: self.not_modified,
        })
    }
}

fn make_ics(events: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:test\r\n{events}END:VCALENDAR\r\n")
}

fn ev(uid: &str, summary: &str, dtstart: &str) -> String {
    format!("BEGIN:VEVENT\r\nUID:{uid}\r\nSUMMARY:{summary}\r\nDTSTART;VALUE=DATE:{dtstart}\r\nEND:VEVENT\r\n")
}

#[test]
fn fetch_and_replace_inserts_events_and_updates_etag() {
    let conn = fresh_conn();
    let repo = SubscriptionRepo::new(&conn);
    let sub = repo.list().unwrap()[0].clone();
    let sub_id = sub.id.unwrap();
    let ics = make_ics(&format!("{}{}", ev("a", "A", "20260601"), ev("b", "B", "20260602")));
    let http = StubHttp {
        body: ics,
        etag: Some("W/\"abc\"".into()),
        not_modified: false,
        seen_etag: Mutex::new(None),
    };
    let stats = fetch_and_replace(Box::new(http), &conn, sub_id, &sub.url, None).unwrap();
    assert_eq!(stats.inserted, 2);

    let subs = repo.list().unwrap();
    let after = subs.iter().find(|s| s.id == Some(sub_id)).unwrap();
    assert_eq!(after.etag.as_deref(), Some("W/\"abc\""));
    assert!(after.last_fetch_at.is_some());
}

#[test]
fn fetch_and_replace_skips_when_not_modified() {
    let conn = fresh_conn();
    let repo = SubscriptionRepo::new(&conn);
    let sub = repo.list().unwrap()[0].clone();
    let sub_id = sub.id.unwrap();
    repo.replace_imported(sub_id, &[ev("orig", "Orig", "20260601").as_str().into()]).unwrap();

    let http = StubHttp {
        body: String::new(),
        etag: Some("etag-1".into()),
        not_modified: true,
        seen_etag: Mutex::new(None),
    };
    fetch_and_replace(Box::new(http), &conn, sub_id, &sub.url, Some("etag-1")).unwrap();
    let imported = repo.list_imported_for_month(2026, 6).unwrap();
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0].summary, "Orig");
}
```

- [ ] **Step 2: Run new tests to verify they fail**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test subscription_repo fetch_and_replace`
Expected: compile error (`HttpFetch` does not exist).

- [ ] **Step 3: Implement `src/ics/fetcher.rs`**

```rust
use crate::data::subscription::{ImportedEvent, SubscriptionRepo};
use crate::error::{AppError, Result};
use rusqlite::Connection;
use std::time::Instant;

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

pub struct UreqHttpFetch;

impl HttpFetch for UreqHttpFetch {
    fn get(&self, url: &str, etag: Option<&str>) -> Result<HttpResponse> {
        let req = ureq::get(url);
        let req = if let Some(e) = etag {
            req.set("If-None-Match", e)
        } else {
            req
        };
        match req.call() {
            Ok(resp) => {
                let etag = resp.header("ETag").map(|s| s.to_string());
                let body = resp.into_string().map_err(AppError::Io)?;
                Ok(HttpResponse { body, etag, not_modified: false })
            }
            Err(ureq::Error::Status(304, resp)) => {
                let etag = resp.header("ETag").map(|s| s.to_string());
                Ok(HttpResponse { body: String::new(), etag, not_modified: true })
            }
            Err(e) => Err(AppError::Http(e)),
        }
    }
}

pub fn fetch_and_replace(
    http: Box<dyn HttpFetch>,
    conn: &Connection,
    sub_id: i64,
    url: &str,
    current_etag: Option<&str>,
) -> Result<FetchStats> {
    let start = Instant::now();
    let resp = http.get(url, current_etag)?;
    let repo = SubscriptionRepo::new(conn);
    let now = chrono::Utc::now().timestamp();

    if resp.not_modified {
        repo.update_fetch_meta(sub_id, now, current_etag)?;
        return Ok(FetchStats { total: 0, inserted: 0, skipped: 0, duration_ms: start.elapsed().as_millis() as u64 });
    }

    let total_text_len = resp.body.len();
    let events: Vec<ImportedEvent> = crate::ics::parser::parse_ics(&resp.body)?;
    let total = events.len();
    let inserted = repo.replace_imported(sub_id, &events)?;
    repo.update_fetch_meta(sub_id, now, resp.etag.as_deref())?;
    let _ = total_text_len;
    Ok(FetchStats {
        total,
        inserted,
        skipped: 0,
        duration_ms: start.elapsed().as_millis() as u64,
    })
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test subscription_repo`
Expected: 6 passed (4 repo + 2 fetch).

- [ ] **Step 5: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/ics/fetcher.rs tests/subscription_repo.rs
git commit -m "feat: HttpFetch trait + fetch_and_replace with stub test"
```

---

## Task 9: Lunar wrapper

**Files:**
- Create: `src/lunar.rs`
- Modify: `src/lib.rs` (add `pub mod lunar;`)
- Create: `tests/lunar.rs`

**Interfaces:**
- Produces: `lunar::LunarInfo { lunar_year, lunar_month, lunar_day, is_leap_month, ganzhi_year, solar_term }` and `lunar::lunar_for_date(d: NaiveDate) -> LunarInfo`.

- [ ] **Step 1: Write failing test `tests/lunar.rs`**

```rust
use chinese_calendar::lunar::{lunar_for_date, LunarInfo};
use chrono::NaiveDate;

#[test]
fn lunar_for_2025_spring_festival() {
    let info = lunar_for_date(NaiveDate::from_ymd_opt(2025, 1, 29).unwrap());
    // Chinese New Year 2025 = 农历正月初一
    assert_eq!(info.lunar_month, 1);
    assert_eq!(info.lunar_day, 1);
    assert!(!info.is_leap_month);
    assert_eq!(info.ganzhi_year, "乙巳");
}

#[test]
fn solar_term_at_spring_equinox_2026() {
    let info = lunar_for_date(NaiveDate::from_ymd_opt(2026, 3, 20).unwrap());
    assert_eq!(info.solar_term.as_deref(), Some("春分"));
}

#[test]
fn no_solar_term_on_a_normal_day() {
    let info = lunar_for_date(NaiveDate::from_ymd_opt(2026, 3, 21).unwrap());
    assert_eq!(info.solar_term, None);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test lunar`
Expected: compile error (`lunar` module missing).

- [ ] **Step 3: Inspect `lunardate` API**

Run: `cargo doc --open -p lunardate` (or read the source). Identify:
- The function to convert a Gregorian date to a lunar date.
- The accessor for solar term on a given day.

If the API uses different types / field names than assumed below, adapt the wrapper to match. The wrapper must still expose `lunar_for_date(NaiveDate) -> LunarInfo` with the fields listed.

- [ ] **Step 4: Implement `src/lunar.rs`**

```rust
use chrono::NaiveDate;
use lunardate::LunarDate;

#[derive(Debug, Clone)]
pub struct LunarInfo {
    pub lunar_year: i32,
    pub lunar_month: u32,
    pub lunar_day: u32,
    pub is_leap_month: bool,
    pub ganzhi_year: String,
    pub solar_term: Option<String>,
}

pub fn lunar_for_date(d: NaiveDate) -> LunarInfo {
    let ld = LunarDate::from_naivedate(d);
    let (y, m, day, leap) = ld.to_lunar_date_tuple();
    let ganzhi_year = format_ganzhi(ld.get_ganzhi_year());
    let solar_term = ld.get_solar_term().filter(|s| !s.is_empty());
    LunarInfo {
        lunar_year: y,
        lunar_month: m,
        lunar_day: day,
        is_leap_month: leap,
        ganzhi_year,
        solar_term,
    }
}

fn format_ganzhi(idx: u32) -> String {
    // lunardate returns 0..59 ganzhi index; map to 天干 + 地支 characters.
    const TIANGAN: &[char] = &['甲','乙','丙','丁','戊','己','庚','辛','壬','癸'];
    const DIZHI:  &[char] = &['子','丑','寅','卯','辰','巳','午','未','申','酉','戌','亥'];
    let tg = TIANGAN[(idx as usize) % 10];
    let dz = DIZHI[(idx as usize) % 12];
    let mut s = String::with_capacity(3);
    s.push(tg);
    s.push(dz);
    // Trailing year identifier omitted (天干地支 year name is two chars; some variants add "年").
    s
}
```

NOTE: this Step 4 is the most likely place for adaptation. The `lunardate` API surface (`LunarDate::from_naivedate`, `to_lunar_date_tuple`, `get_ganzhi_year`, `get_solar_term`) is version-dependent. Adjust to match the actual installed `lunardate` version. The `ganzhi_year` returned by `lunar_for_date` must equal `"乙巳"` for the 2025 Spring Festival test — if the wrapper returns a numeric index or different string, change `format_ganzhi` or the test.

- [ ] **Step 5: Wire module in `src/lib.rs`**

```rust
pub mod config;
pub mod data;
pub mod error;
pub mod ics;
pub mod lunar;

pub fn run() -> error::Result<()> {
    Ok(())
}
```

- [ ] **Step 6: Run tests, adapt Step 4 until they pass**

Run: `cd /var/www/workspace/chinese-calendar && cargo test --test lunar`
Expected: 3 passed. If the `lunardate` API differs, fix the wrapper (not the tests) and re-run.

- [ ] **Step 7: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/lunar.rs tests/lunar.rs src/lib.rs
git commit -m "feat: lunar wrapper around lunardate crate"
```

---

## Task 10: App struct + eframe integration + threading

**Files:**
- Create: `src/app.rs`
- Modify: `src/lib.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Produces:
  - `app::AppMessage` enum: `FetchStarted { sub_id }`, `FetchDone { sub_id, result: Result<FetchStats, String> }`
  - `app::App` struct (holds `Connection`, `Config`, `mpsc::Receiver<AppMessage>`, `mpsc::Sender<AppMessage>`, `Box<dyn HttpFetch>`, current view state, dialog state)
  - `app::App::new() -> Result<Self>`
  - `impl eframe::App for App`
  - `chinese_calendar::run() -> Result<()>` builds `App` and calls `eframe::run_native`

- [ ] **Step 1: Implement `src/app.rs`**

```rust
use crate::config::{Config, ViewMode};
use crate::data::event::{Event, EventRepo, RepeatKind};
use crate::data::subscription::{ImportedEvent, Subscription, SubscriptionRepo};
use crate::error::{AppError, Result};
use crate::ics::fetcher::{fetch_and_replace, FetchStats, HttpFetch, UreqHttpFetch};
use chrono::{Datelike, Local, NaiveDate};
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

#[derive(Debug)]
pub enum AppMessage {
    FetchDone { sub_id: i64, result: std::result::Result<FetchStats, String> },
}

pub struct App {
    pub conn: Connection,
    pub db_path: PathBuf,
    pub config: Config,
    pub http: Box<dyn HttpFetch>,
    pub rx: Receiver<AppMessage>,
    pub tx: Sender<AppMessage>,
    pub view: ViewState,
    pub status: String,
    pub settings_open: bool,
    pub dialog: Option<DialogState>,
}

#[derive(Debug, Clone)]
pub struct ViewState {
    pub year: i32,
    pub month: u32,
    pub selected: Option<NaiveDate>,
}

impl ViewState {
    pub fn today() -> Self {
        let now = Local::now().date_naive();
        Self { year: now.year(), month: now.month(), selected: Some(now) }
    }
}

#[derive(Debug, Clone)]
pub enum DialogState {
    Create { draft: Event },
    Edit { original_id: i64, draft: Event },
}

impl App {
    pub fn new() -> Result<Self> {
        let dir = crate::config::data_dir();
        std::fs::create_dir_all(&dir)?;
        let db_path = dir.join("db.sqlite");
        let conn = Connection::open(&db_path)?;
        crate::data::init_schema(&conn)?;
        let config = crate::config::load().unwrap_or_default();
        let (tx, rx) = std::sync::mpsc::channel();
        let view = match config.last_viewed_date {
            Some(d) => ViewState { year: d.year(), month: d.month(), selected: Some(d) },
            None => ViewState::today(),
        };
        Ok(Self {
            conn,
            db_path,
            config,
            http: Box::new(UreqHttpFetch),
            rx,
            tx,
            view,
            status: String::new(),
            settings_open: false,
            dialog: None,
        })
    }

    pub fn trigger_fetch(&self, sub_id: i64) {
        let conn = Connection::open(&self.db_path).expect("reopen db");
        let subs = SubscriptionRepo::new(&conn).list().expect("list subs");
        let sub = match subs.into_iter().find(|s| s.id == Some(sub_id)) {
            Some(s) => s,
            None => return,
        };
        let http: Box<dyn HttpFetch> = Box::new(UreqHttpFetch);
        let url = sub.url.clone();
        let etag = sub.etag.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = fetch_and_replace(http, &conn, sub_id, &url, etag.as_deref())
                .map_err(|e| e.to_string());
            let _ = tx.send(AppMessage::FetchDone { sub_id, result });
        });
    }

    pub fn drain_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                AppMessage::FetchDone { sub_id, result } => {
                    match result {
                        Ok(stats) => {
                            self.status = format!("订阅 #{} 同步完成: 新增 {} 条", sub_id, stats.inserted);
                        }
                        Err(e) => {
                            self.status = format!("订阅 #{} 同步失败: {}", sub_id, e);
                        }
                    }
                }
            }
        }
    }

    pub fn save_config(&self) {
        let mut cfg = self.config.clone();
        cfg.last_viewed_date = self.view.selected.or_else(|| NaiveDate::from_ymd_opt(self.view.year, self.view.month, 1));
        cfg.current_view = self.config.current_view;
        let _ = crate::config::save(&cfg);
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_messages();
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                if ui.button("上一月").clicked() {
                    if self.view.month == 1 { self.view.month = 12; self.view.year -= 1; }
                    else { self.view.month -= 1; }
                }
                if ui.button("下一月").clicked() {
                    if self.view.month == 12 { self.view.month = 1; self.view.year += 1; }
                    else { self.view.month += 1; }
                }
                if ui.button("今天").clicked() {
                    let t = Local::now().date_naive();
                    self.view.year = t.year(); self.view.month = t.month(); self.view.selected = Some(t);
                }
                ui.separator();
                if ui.button(if self.config.current_view == ViewMode::Month { "切换: 日视图" } else { "切换: 月视图" }).clicked() {
                    self.config.current_view = match self.config.current_view { ViewMode::Month => ViewMode::Day, ViewMode::Day => ViewMode::Month };
                }
                ui.separator();
                if ui.button("设置").clicked() { self.settings_open = !self.settings_open; }
            });
        });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.label(&self.status);
        });
        if self.settings_open {
            egui::SidePanel::right("settings").show(ctx, |ui| {
                crate::ui::settings_panel::show(ui, self);
            });
        }
        egui::CentralPanel::default().show(ctx, |ui| match self.config.current_view {
            ViewMode::Month => crate::ui::month_view::show(ui, self),
            ViewMode::Day => crate::ui::day_view::show(ui, self),
        });
        if let Some(dlg) = self.dialog.clone() {
            crate::ui::event_dialog::show(ctx, self, dlg);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_config();
    }
}
```

- [ ] **Step 2: Stub UI modules so the lib compiles**

`src/ui/mod.rs`:
```rust
pub mod day_view;
pub mod event_dialog;
pub mod month_view;
pub mod settings_panel;
```

`src/ui/month_view.rs`, `src/ui/day_view.rs`, `src/ui/event_dialog.rs`, `src/ui/settings_panel.rs`: each contains:

```rust
use crate::app::App;
use egui::Ui;

pub fn show(_ui: &mut Ui, _app: &mut App) {}
```

(event_dialog takes `ctx` and `DialogState`; stub accordingly:)

`src/ui/event_dialog.rs`:
```rust
use crate::app::{App, DialogState};
use egui::Context;

pub fn show(_ctx: &Context, _app: &mut App, _dlg: DialogState) {}
```

- [ ] **Step 3: Wire `app` and `ui` modules in `src/lib.rs`**

```rust
pub mod app;
pub mod config;
pub mod data;
pub mod error;
pub mod ics;
pub mod lunar;
pub mod ui;

use error::Result;

pub fn run() -> Result<()> {
    let app = app::App::new()?;
    let viewport = egui::viewport::ViewportBuilder::default()
        .with_title("万年历");
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native("万年历", options, Box::new(|_cc| Ok(Box::new(app) as Box<dyn eframe::App>)))?;
    Ok(())
}
```

- [ ] **Step 4: Update `src/main.rs`**

```rust
fn main() -> chinese_calendar::error::Result<()> {
    chinese_calendar::run()
}
```

(unchanged)

- [ ] **Step 5: Verify it compiles**

Run: `cd /var/www/workspace/chinese-calendar && cargo check`
Expected: compiles with no errors. Warnings allowed (unused stub parameters).

- [ ] **Step 6: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/app.rs src/ui src/lib.rs src/main.rs
git commit -m "feat: App struct with eframe integration, channel, lifecycle"
```

---

## Task 11: Month view

**Files:**
- Modify: `src/ui/month_view.rs`

**Interfaces:** Replaces the stub. `show(ui, app)` reads `EventRepo::list_for_month` + `SubscriptionRepo::list_imported_for_month`, renders a 7×6 grid, calls back to `app.view.selected` on cell click.

- [ ] **Step 1: Implement `src/ui/month_view.rs`**

```rust
use crate::app::App;
use crate::lunar::lunar_for_date;
use chrono::{Datelike, NaiveDate, Weekday};
use egui::{Color32, RichText, Ui};

pub fn show(ui: &mut Ui, app: &mut App) {
    let view_year = app.view.year;
    let view_month = app.view.month;
    let first = NaiveDate::from_ymd_opt(view_year, view_month, 1).unwrap();
    let first_weekday = first.weekday().num_days_from_monday(); // 0..6
    let days_in_month: i32 = if view_month == 12 {
        NaiveDate::from_ymd_opt(view_year + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(view_year, view_month + 1, 1).unwrap()
    }
    .signed_duration_since(first)
    .num_days();

    let events = crate::data::event::EventRepo::new(&app.conn)
        .list_for_month(view_year, view_month)
        .unwrap_or_default();
    let imported = crate::data::subscription::SubscriptionRepo::new(&app.conn)
        .list_imported_for_month(view_year, view_month)
        .unwrap_or_default();

    ui.heading(format!("{} 年 {} 月", view_year, view_month));
    ui.horizontal(|ui| {
        for h in ["一", "二", "三", "四", "五", "六", "日"] {
            ui.allocate_ui(egui::vec2(80.0, 20.0), |ui| ui.strong(h));
        }
    });
    ui.separator();

    let mut day_counter = 1 - first_weekday as i32;
    for _row in 0..6 {
        ui.horizontal(|ui| {
            for col in 0..7 {
                if day_counter < 1 || day_counter > days_in_month {
                    ui.allocate_ui(egui::vec2(80.0, 70.0), |ui| {
                        ui.label("");
                    });
                } else {
                    let d = NaiveDate::from_ymd_opt(view_year, view_month, day_counter as u32).unwrap();
                    let is_today = Some(d) == app.view.selected;
                    let bg = if is_today { Color32::from_rgb(220, 235, 255) } else { Color32::TRANSPARENT };
                    ui.allocate_ui(egui::vec2(80.0, 70.0), |ui| {
                        egui::Frame::none().fill(bg).show(ui, |ui| {
                            let lunar = lunar_for_date(d);
                            let sub_text = if lunar.lunar_day == 1 {
                                format!("{}月", lunar.lunar_month)
                            } else if lunar.solar_term.is_some() {
                                lunar.solar_term.clone().unwrap_or_default()
                            } else {
                                format!("{}日", lunar.lunar_day)
                            };
                            let resp = ui.button(
                                RichText::new(format!("{}\n{}", d.day(), sub_text)).size(13.0)
                            );
                            if resp.clicked() {
                                app.view.selected = Some(d);
                                app.config.current_view = crate::config::ViewMode::Day;
                            }
                            let ev_local: Vec<&crate::data::event::Event> = events.iter().filter(|e| e.date == d).collect();
                            for e in ev_local.iter().take(2) {
                                ui.label(RichText::new(&e.title).color(Color32::from_rgb(220, 120, 0)).size(11.0));
                            }
                            let ev_imp: Vec<&crate::data::subscription::ImportedEvent> = imported.iter().filter(|e| e.start_date == d).collect();
                            for e in ev_imp.iter().take(2 - ev_local.len().min(2)) {
                                ui.label(RichText::new(&e.summary).color(Color32::from_rgb(40, 100, 200)).size(11.0));
                            }
                        });
                    });
                }
                day_counter += 1;
            }
        });
    }
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cd /var/www/workspace/chinese-calendar && cargo check`
Expected: compiles.

- [ ] **Step 3: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/ui/month_view.rs
git commit -m "feat: month view grid with solar + lunar + event chips"
```

---

## Task 12: Day view

**Files:**
- Modify: `src/ui/day_view.rs`

**Interfaces:** Replaces stub. Shows selected day events, "+ 新建备忘" button (opens `DialogState::Create`).

- [ ] **Step 1: Implement `src/ui/day_view.rs`**

```rust
use crate::app::{App, DialogState};
use crate::data::event::{Event, EventRepo, RepeatKind};
use crate::lunar::lunar_for_date;
use chrono::Local;
use egui::{Color32, RichText, Ui};

pub fn show(ui: &mut Ui, app: &mut App) {
    let selected = app.view.selected.unwrap_or_else(|| Local::now().date_naive());
    app.view.selected = Some(selected);

    let lunar = lunar_for_date(selected);
    ui.heading(format!(
        "{} 年 {} 月 {} 日  农历 {}{}月{}",
        selected.format("%Y"),
        selected.format("%m"),
        selected.format("%d"),
        if lunar.is_leap_month { "闰" } else { "" },
        lunar.lunar_month,
        lunar.lunar_day
    ));
    if let Some(t) = &lunar.solar_term {
        ui.label(RichText::new(format!("节气: {}", t)).color(Color32::from_rgb(180, 50, 50)));
    }
    ui.separator();

    let events: Vec<Event> = EventRepo::new(&app.conn)
        .list_for_month(selected.format("%Y").to_string().parse().unwrap_or(2026), selected.format("%m").to_string().parse().unwrap_or(1))
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.date == selected)
        .collect();
    let imported = crate::data::subscription::SubscriptionRepo::new(&app.conn)
        .list_imported_for_month(
            selected.format("%Y").to_string().parse().unwrap_or(2026),
            selected.format("%m").to_string().parse().unwrap_or(1),
        )
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.start_date <= selected && selected < e.end_date.unwrap_or(e.start_date.succ_opt().unwrap_or(selected)))
        .collect::<Vec<_>>();

    if ui.button("+ 新建备忘").clicked() {
        let now = chrono::Utc::now().timestamp();
        app.dialog = Some(DialogState::Create {
            draft: Event {
                id: None,
                title: String::new(),
                note: String::new(),
                date: selected,
                repeat_kind: RepeatKind::None,
                created_at: now,
                updated_at: now,
            },
        });
    }

    ui.add_space(8.0);
    ui.label(RichText::new("本地备忘").strong());
    if events.is_empty() {
        ui.label("（无）");
    } else {
        for e in &events {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&e.title).strong());
                ui.label(match e.repeat_kind {
                    RepeatKind::None => "",
                    RepeatKind::Yearly => " (每年)",
                    RepeatKind::Monthly => " (每月)",
                });
                if ui.button("编辑").clicked() {
                    app.dialog = Some(DialogState::Edit { original_id: e.id.unwrap(), draft: e.clone() });
                }
                if ui.button("删除").clicked() {
                    let _ = EventRepo::new(&app.conn).delete(e.id.unwrap());
                }
            });
            if !e.note.is_empty() { ui.label(&e.note); }
        }
    }

    ui.add_space(8.0);
    ui.label(RichText::new("订阅事件").strong());
    if imported.is_empty() {
        ui.label("（无）");
    } else {
        for e in &imported {
            ui.label(&e.summary);
            if !e.description.is_empty() { ui.label(&e.description); }
        }
    }
}
```

Note: the date parsing via `format().parse()` is a shortcut to keep the stub focused on rendering; if `chrono::Local::now()` style is preferred, replace with proper `Datelike` calls. The exact list query here filters by `date == selected`, which is sufficient for non-repeating events and the monthly expansion done in `list_for_month`.

- [ ] **Step 2: Verify it compiles**

Run: `cd /var/www/workspace/chinese-calendar && cargo check`
Expected: compiles.

- [ ] **Step 3: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/ui/day_view.rs
git commit -m "feat: day view with event list and create/edit/delete"
```

---

## Task 13: Event dialog

**Files:**
- Modify: `src/ui/event_dialog.rs`

**Interfaces:** Modal `egui::Window` with title/date/note/repeat fields. On save, calls `EventRepo::create` or `update`; on delete, calls `delete`. Sets `app.dialog = None` to close.

- [ ] **Step 1: Implement `src/ui/event_dialog.rs`**

```rust
use crate::app::{App, DialogState};
use crate::data::event::{EventRepo, RepeatKind};
use chrono::NaiveDate;
use egui::{Context, Window};

pub fn show(ctx: &Context, app: &mut App, dlg: DialogState) {
    let mut open = true;
    let mut should_close = false;
    let mut should_delete = false;
    let mut save_clicked = false;

    let title = match &dlg {
        DialogState::Create { .. } => "新建备忘",
        DialogState::Edit { .. } => "编辑备忘",
    };

    let mut draft = match &dlg {
        DialogState::Create { draft } | DialogState::Edit { draft, .. } => draft.clone(),
    };

    Window::new(title)
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.horizontal(|ui| { ui.label("标题"); ui.text_edit_singleline(&mut draft.title); });
            ui.horizontal(|ui| { ui.label("日期"); ui.add(egui_extras::DatePicker::new(&mut draft.date)) });
            ui.label("备注");
            ui.text_edit_multiline(&mut draft.note);

            ui.horizontal(|ui| {
                ui.label("重复");
                ui.radio_value(&mut draft.repeat_kind, RepeatKind::None, "无");
                ui.radio_value(&mut draft.repeat_kind, RepeatKind::Yearly, "每年");
                ui.radio_value(&mut draft.repeat_kind, RepeatKind::Monthly, "每月");
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("保存").clicked() {
                    save_clicked = true;
                    should_close = true;
                }
                if ui.button("取消").clicked() { should_close = true; }
                if matches!(dlg, DialogState::Edit { .. }) {
                    if ui.button("删除").clicked() {
                        should_delete = true;
                        should_close = true;
                    }
                }
            });
        });

    if !open || should_close {
        app.dialog = None;
    }
    if save_clicked {
        let repo = EventRepo::new(&app.conn);
        match dlg {
            DialogState::Create { .. } => { let _ = repo.create(&draft); }
            DialogState::Edit { original_id, .. } => {
                let mut d = draft;
                d.id = Some(original_id);
                let _ = repo.update(&d);
            }
        }
    }
    if should_delete {
        if let DialogState::Edit { original_id, .. } = dlg {
            let _ = EventRepo::new(&app.conn).delete(original_id);
        }
    }
}
```

Note: `egui_extras::DatePicker::new(&mut NaiveDate)` requires the feature not in the original `Cargo.toml`. Add `egui_extras = { version = "0.29", features = ["datepicker"] }` and run `cargo check`. If the datepicker API differs, fall back to three text inputs (year/month/day) parsed into `NaiveDate::from_ymd_opt`. Keep the rest of the dialog unchanged.

- [ ] **Step 2: Enable datepicker feature in `Cargo.toml`**

In the `[dependencies]` block, replace:

```toml
egui-extras = "0.29"
```

with:

```toml
egui-extras = { version = "0.29", features = ["datepicker"] }
```

- [ ] **Step 3: Verify it compiles**

Run: `cd /var/www/workspace/chinese-calendar && cargo check`
Expected: compiles. If datepicker API mismatch, fall back to manual Y/M/D inputs.

- [ ] **Step 4: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/ui/event_dialog.rs Cargo.toml
git commit -m "feat: event dialog with title/date/note/repeat and CRUD wiring"
```

---

## Task 14: Settings panel

**Files:**
- Modify: `src/ui/settings_panel.rs`

**Interfaces:** Lists subscriptions; lets user add a new one (name + URL), delete existing, trigger immediate refresh. Reuses `App::trigger_fetch`.

- [ ] **Step 1: Implement `src/ui/settings_panel.rs`**

```rust
use crate::app::App;
use crate::data::subscription::{Subscription, SubscriptionRepo};
use egui::Ui;

pub fn show(ui: &mut Ui, app: &mut App) {
    ui.heading("订阅");
    ui.separator();
    let subs = SubscriptionRepo::new(&app.conn).list().unwrap_or_default();
    let mut to_delete: Option<i64> = None;
    let mut to_fetch: Option<i64> = None;
    for s in &subs {
        ui.group(|ui| {
            ui.label(format!("名称: {}", s.name));
            ui.label(format!("URL: {}", s.url));
            let fetched = s.last_fetch_at
                .map(|t| chrono::DateTime::from_timestamp(t, 0).map(|dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string()).unwrap_or_else(|| "?".into()))
                .unwrap_or_else(|| "从未".into());
            ui.label(format!("上次刷新: {}", fetched));
            ui.horizontal(|ui| {
                if ui.button("立即刷新").clicked() { to_fetch = s.id; }
                if ui.button("删除").clicked() { to_delete = s.id; }
            });
        });
    }
    if let Some(id) = to_delete { let _ = SubscriptionRepo::new(&app.conn).delete(id); }
    if let Some(id) = to_fetch { app.trigger_fetch(id); }

    ui.separator();
    ui.label("添加订阅");
    let mut name = String::new();
    let mut url = String::new();
    ui.horizontal(|ui| { ui.label("名称"); ui.text_edit_singleline(&mut name); });
    ui.horizontal(|ui| { ui.label("URL");  ui.text_edit_singleline(&mut url); });
    if ui.button("添加").clicked() && !name.is_empty() && !url.is_empty() {
        let _ = SubscriptionRepo::new(&app.conn).create(&Subscription {
            id: None,
            name,
            url,
            last_fetch_at: None,
            etag: None,
        });
    }
}
```

- [ ] **Step 2: Verify it compiles**

Run: `cd /var/www/workspace/chinese-calendar && cargo check`
Expected: compiles.

- [ ] **Step 3: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/ui/settings_panel.rs
git commit -m "feat: settings panel for subscription CRUD + manual refresh"
```

---

## Task 15: Trigger first fetch on startup + final integration

**Files:**
- Modify: `src/app.rs`

**Interfaces:** `App::new()` schedules an initial fetch for the default subscription. Also runs `cargo build --release` to confirm the release artifact compiles on the current platform.

- [ ] **Step 1: Add startup fetch in `App::new()`**

At the end of `App::new()`, before `Ok(Self { ... })`, add:

```rust
        let default_sub = SubscriptionRepo::new(&conn).list().ok().and_then(|v| v.first().cloned());
        if let Some(sub) = default_sub {
            if let Some(id) = sub.id {
                let conn_path = db_path.clone();
                let http: Box<dyn HttpFetch> = Box::new(UreqHttpFetch);
                let url = sub.url.clone();
                let etag = sub.etag.clone();
                let tx_startup = tx.clone();
                std::thread::spawn(move || {
                    let conn = Connection::open(&conn_path).expect("reopen db");
                    let result = fetch_and_replace(http, &conn, id, &url, etag.as_deref())
                        .map_err(|e| e.to_string());
                    let _ = tx_startup.send(AppMessage::FetchDone { sub_id: id, result });
                });
            }
        }
```

- [ ] **Step 2: Verify it compiles**

Run: `cd /var/www/workspace/chinese-calendar && cargo check`
Expected: compiles.

- [ ] **Step 3: Run all tests**

Run: `cd /var/www/workspace/chinese-calendar && cargo test`
Expected: every test passes.

- [ ] **Step 4: Build release**

Run: `cd /var/www/workspace/chinese-calendar && cargo build --release`
Expected: builds without errors. Binary at `target/release/chinese-calendar`.

- [ ] **Step 5: Smoke-test launch (Linux dev only)**

Run: `cd /var/www/workspace/chinese-calendar && timeout 3 ./target/release/chinese-calendar || true`
Expected: window opens for ~3 seconds; process exits when killed. On headless CI / sandbox, the eframe runtime may fail to initialize a window — that is acceptable here; the release build success is the gate. Cross-platform launch verification happens manually on Windows / macOS.

- [ ] **Step 6: Commit**

```bash
cd /var/www/workspace/chinese-calendar
git add src/app.rs
git commit -m "feat: trigger initial subscription fetch on startup"
```

---

## Self-Review Checklist (run after writing plan)

**Spec coverage:**
- §3 tech stack → Tasks 1, 4, 6, 7, 8, 9. ✓
- §4 project layout → each file in plan maps to a task. ✓
- §5.1 schema → Task 3. ✓
- §5.2 CRUD rules → Tasks 4, 6. ✓
- §6.1 AppError → Task 1. ✓
- §6.2 config → Task 2. ✓
- §6.3 Event + EventRepo + list_for_month → Tasks 4, 5. ✓
- §6.4 Subscription + ImportedEvent + replace_imported + list_imported_for_month → Task 6. ✓
- §6.5 parse_ics → Task 7. ✓
- §6.6 HttpFetch + fetch_and_replace + UreqHttpFetch + replace_imported → Tasks 6, 8. ✓
- §6.7 lunar wrapper → Task 9. ✓
- §6.8 UI modules → Tasks 11, 12, 13, 14. ✓
- §7 lifecycle → Tasks 10, 15. ✓
- §8 error handling → UI shows status text (Task 10). Network errors map to `AppError::Http` and surface via `status` field. ✓
- §9 testing → unit tests in Tasks 4, 5, 7, 8 (via `subscription_repo.rs`), 9; integration tests in Task 3, 4, 6, 8. UI manual. ✓
- §10 deps → Task 1, with datepicker feature added in Task 13. ✓
- §11 deferred items respected → no export, no packaging code. ✓
- §12 success criteria → Task 15 builds release + tests pass. ✓

**Placeholder scan:** Step 4 of Task 9 and the datepicker fallback note in Task 13 call out specific known-adaptation points. No `TODO`/`TBD` elsewhere.

**Type consistency:** `Event::id` `Option<i64>` consistent across Task 4 (CRUD), Task 5 (list_for_month preserves id), Task 12 (uses `e.id.unwrap()`), Task 13 (stores `original_id`). `Subscription::id` consistent. `RepeatKind` variants match. `AppMessage::FetchDone { sub_id, result }` matches between Task 10 spawn and `drain_messages`. `HttpFetch::get` signature matches both stub (Task 8) and `UreqHttpFetch` impl.
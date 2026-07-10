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
        // Seed the three built-in subscriptions on first launch.
        let defaults: &[(&str, &str)] = &[
            ("中国节假日", "https://yangh9.github.io/ChinaCalendar/calendar.ics"),
            ("法定节假日与补班", "https://cal.bboy.app/holiday.ics"),
            ("老黄历", "https://cal.bboy.app/almanac.ics"),
        ];
        for (name, url) in defaults {
            conn.execute(
                "INSERT INTO subscriptions (name, url, last_fetch_at, etag) VALUES (?, ?, NULL, NULL)",
                rusqlite::params![name, url],
            )?;
        }
    }

    Ok(())
}

pub mod event;
pub mod subscription;

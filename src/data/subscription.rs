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
        // Prevent deletion of the default seeded subscriptions.
        let is_default: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM subscriptions WHERE id = ? AND (
                name IN ('中国节假日', '法定节假日与补班', '老黄历') OR
                url IN ('https://yangh9.github.io/ChinaCalendar/calendar.ics',
                        'https://cal.bboy.app/holiday.ics',
                        'https://cal.bboy.app/almanac.ics')
            ))",
            rusqlite::params![id],
            |r| r.get(0),
        ).unwrap_or(false);

        if is_default {
            return Ok(());
        }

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
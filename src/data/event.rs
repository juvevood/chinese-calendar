use crate::error::{AppError, Result};
use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, Error as SqliteError, Row};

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
        stmt.query_row(rusqlite::params![id], row_to_event)
            .map_err(|e| match e {
                SqliteError::QueryReturnedNoRows => {
                    AppError::Config(format!("event {} not found", id))
                }
                other => AppError::Db(other),
            })
    }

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
                    let (_y, m, d) = (e.date.year(), e.date.month(), e.date.day());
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
}
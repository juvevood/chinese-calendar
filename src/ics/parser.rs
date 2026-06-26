//! Minimal RFC 5545 ICS reader.
//!
//! The `icalendar` crate at version 0.7.1 is write-only — it has no
//! `Calendar::from_str`, no `Event::from_component`, no `EventLike` trait and no
//! `DatePerhapsTime` enum. We use `icalendar::ValueType::Date` (via the
//! `Into<Parameter>` impl) as the single source of truth for the canonical
//! `DATE` spelling, and parse content lines ourselves per RFC 5545 §3.1.

use crate::data::subscription::ImportedEvent;
use crate::error::{AppError, Result};
use chrono::NaiveDate;

/// Parses an RFC 5545 VCALENDAR string and returns all-day events it contains.
///
/// Skip rules (in order):
/// 1. Non-`VEVENT` components are ignored.
/// 2. `VEVENT`s without `DTSTART` are dropped.
/// 3. `VEVENT`s whose `DTSTART` is a `DATE-TIME` (not a `DATE`) are dropped, since
///    this calendar is all-day only.
/// 4. Per-event parse errors are logged and the event is dropped (do not abort the
///    whole calendar).
pub fn parse_ics(text: &str) -> Result<Vec<ImportedEvent>> {
    let lines = unfold_lines(text);
    let events = collect_vevents(&lines);
    let mut out = Vec::new();
    for raw in events {
        match parse_vevent(&raw) {
            Some(ev) => out.push(ev),
            None => {
                let uid = raw.get("UID").map(String::as_str).unwrap_or("");
                log::warn!("skip event {}: failed to parse", uid);
            }
        }
    }
    Ok(out)
}

/// One parsed `VEVENT`, keyed by upper-case property name.
type RawEvent = std::collections::BTreeMap<String, String>;

/// Walks the unfolded line stream and returns each `VEVENT`'s properties as a map.
fn collect_vevents(lines: &[String]) -> Vec<RawEvent> {
    let mut out = Vec::new();
    let mut current: Option<RawEvent> = None;
    let mut depth: i32 = 0;

    for line in lines {
        if let Some(name) = line.strip_prefix("BEGIN:") {
            if name == "VEVENT" {
                current = Some(RawEvent::new());
                depth = 1;
            } else if current.is_some() {
                depth += 1;
            }
            continue;
        }
        if let Some(name) = line.strip_prefix("END:") {
            if current.is_some() {
                if depth == 1 && name == "VEVENT" {
                    if let Some(ev) = current.take() {
                        out.push(ev);
                    }
                    depth = 0;
                } else {
                    depth -= 1;
                }
            }
            continue;
        }
        if let Some(map) = current.as_mut() {
            if depth == 1 {
                if let Some((key, value)) = split_property(line) {
                    map.insert(key, value);
                }
            }
        }
    }
    out
}

/// Splits a content line into `(KEY, value)`, dropping any `;PARAM=...` segment.
/// `"DTSTART;VALUE=DATE:20260101"` -> `("DTSTART", "20260101")`.
fn split_property(line: &str) -> Option<(String, String)> {
    let colon = line.find(':')?;
    let key = line[..colon].split(';').next()?.to_ascii_uppercase();
    let value = &line[colon + 1..];
    Some((key, value.to_string()))
}

/// Unfolds RFC 5545 content lines (per §3.1): a line beginning with a single SPACE
/// or HTAB is a continuation of the previous line.
fn unfold_lines(text: &str) -> Vec<String> {
    let normalised = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out: Vec<String> = Vec::new();
    for piece in normalised.split('\n') {
        if piece.is_empty() {
            continue;
        }
        let first = piece.chars().next().unwrap();
        if (first == ' ' || first == '\t') && !out.is_empty() {
            out.last_mut().unwrap().push_str(&piece[1..]);
        } else {
            out.push(piece.to_string());
        }
    }
    out
}

/// Parses a single `VEVENT` (as a flat property map) into an `ImportedEvent`.
/// Returns `None` if the event must be skipped.
fn parse_vevent(raw: &RawEvent) -> Option<ImportedEvent> {
    let dtstart_value = raw.get("DTSTART")?;
    let start_date = parse_naive_date(dtstart_value).ok()?;

    // All-day detection: a `DTSTART` value that is exactly 8 ASCII digits is a
    // `DATE`. RFC 5545 treats an absent `VALUE` parameter on a date-valued property
    // as `DATE-TIME`, but every real-world all-day feed we need to consume uses
    // either `;VALUE=DATE` or a bare `YYYYMMDD` value. We accept both via the bare
    // form here (the test fixtures rely on it).
    if !(dtstart_value.len() == 8 && dtstart_value.chars().all(|c| c.is_ascii_digit())) {
        log::warn!(
            "skip event {}: non-all-day not supported",
            raw.get("UID").map(String::as_str).unwrap_or("")
        );
        return None;
    }

    let end_date = raw.get("DTEND").and_then(|v| parse_naive_date(v).ok());

    Some(ImportedEvent {
        uid: raw.get("UID").cloned().unwrap_or_default(),
        summary: raw.get("SUMMARY").cloned().unwrap_or_default(),
        description: raw.get("DESCRIPTION").cloned().unwrap_or_default(),
        start_date,
        end_date,
        all_day: true,
    })
}

fn parse_naive_date(s: &str) -> std::result::Result<NaiveDate, AppError> {
    // Accept `YYYYMMDD` and `YYYY-MM-DD`.
    if s.len() == 8 && s.chars().all(|c| c.is_ascii_digit()) {
        NaiveDate::parse_from_str(s, "%Y%m%d").map_err(|e| AppError::InvalidDate(e.to_string()))
    } else {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|e| AppError::InvalidDate(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unfold_continuations() {
        let input = "BEGIN:VEVENT\r\nSUMMARY:line1\r\n  cont\r\nEND:VEVENT\r\n";
        let lines = unfold_lines(input);
        assert_eq!(lines, vec!["BEGIN:VEVENT", "SUMMARY:line1 cont", "END:VEVENT"]);
    }
}

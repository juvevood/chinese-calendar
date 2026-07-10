use chinese_calendar::data::subscription::{ImportedEvent, Subscription, SubscriptionRepo};
use chinese_calendar::ics::fetcher::{fetch_and_replace, HttpFetch, HttpResponse};
use chrono::NaiveDate;
use rusqlite::Connection;
use std::sync::Mutex;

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
    // Create a custom subscription (since default ones are protected from deletion)
    let sub_id = repo
        .create(&Subscription {
            id: None,
            name: "custom_sub".into(),
            url: "https://example.com/custom.ics".into(),
            last_fetch_at: None,
            etag: None,
        })
        .unwrap();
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

struct StubHttp {
    body: String,
    etag: Option<String>,
    not_modified: bool,
    #[allow(dead_code)]
    seen_etag: Mutex<Option<String>>,
}

impl HttpFetch for StubHttp {
    fn get(
        &self,
        _url: &str,
        etag: Option<&str>,
    ) -> chinese_calendar::error::Result<HttpResponse> {
        *self.seen_etag.lock().unwrap() = etag.map(|s| s.to_string());
        Ok(HttpResponse {
            body: self.body.clone(),
            etag: self.etag.clone(),
            not_modified: self.not_modified,
        })
    }
}

fn make_ics(events: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:test\r\n{events}END:VCALENDAR\r\n"
    )
}

fn ics_ev(uid: &str, summary: &str, dtstart: &str) -> String {
    format!(
        "BEGIN:VEVENT\r\nUID:{uid}\r\nSUMMARY:{summary}\r\nDTSTART;VALUE=DATE:{dtstart}\r\nEND:VEVENT\r\n"
    )
}

#[test]
fn fetch_and_replace_inserts_events_and_updates_etag() {
    let conn = fresh_conn();
    let repo = SubscriptionRepo::new(&conn);
    let sub = repo.list().unwrap()[0].clone();
    let sub_id = sub.id.unwrap();
    let ics = make_ics(&format!(
        "{}{}",
        ics_ev("a", "A", "20260601"),
        ics_ev("b", "B", "20260602")
    ));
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
    repo.replace_imported(sub_id, &[ev("orig", "Orig", "2026-06-01")])
        .unwrap();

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

/// Mirrors the day-view half-open `[start_date, end_date)` filter so a
/// regression that quietly drops events from the day view gets caught.
/// 1-day events with DTEND = start + 1 day should appear only on `start`.
/// Empty subscriptions (start_date < month boundary, end_date > month
/// boundary) should still appear on every day they overlap.
#[test]
fn day_view_filter_includes_overlapping_events() {
    let conn = fresh_conn();
    let repo = SubscriptionRepo::new(&conn);
    let sub_id = repo.list().unwrap()[0].id.unwrap();
    repo.replace_imported(
        sub_id,
        &[
            // Single-day event on July 1.
            ImportedEvent {
                uid: "u1".into(),
                summary: "建党日".into(),
                description: String::new(),
                start_date: NaiveDate::from_ymd_opt(2026, 7, 1).unwrap(),
                end_date: Some(NaiveDate::from_ymd_opt(2026, 7, 2).unwrap()),
                all_day: true,
            },
            // Multi-day range July 7-8 (so July 7 inclusive, July 8 excluded).
            ImportedEvent {
                uid: "u2".into(),
                summary: "抗战".into(),
                description: String::new(),
                start_date: NaiveDate::from_ymd_opt(2026, 7, 7).unwrap(),
                end_date: Some(NaiveDate::from_ymd_opt(2026, 7, 8).unwrap()),
                all_day: true,
            },
            // Multi-day July 15-25 (covers the 23rd, the day we care about).
            ImportedEvent {
                uid: "u3".into(),
                summary: "初伏".into(),
                description: String::new(),
                start_date: NaiveDate::from_ymd_opt(2026, 7, 15).unwrap(),
                end_date: Some(NaiveDate::from_ymd_opt(2026, 7, 25).unwrap()),
                all_day: true,
            },
        ],
    )
    .unwrap();

    let july = repo.list_imported_for_month(2026, 7).unwrap();

    let visible_on = |day: u32| -> Vec<String> {
        let selected = NaiveDate::from_ymd_opt(2026, 7, day).unwrap();
        july.iter()
            .filter(|e| {
                let excl = e.end_date.unwrap_or_else(|| {
                    e.start_date.succ_opt().unwrap_or(selected)
                });
                e.start_date <= selected && selected < excl
            })
            .map(|e| e.summary.clone())
            .collect()
    };

    assert_eq!(visible_on(1), vec!["建党日"]);
    assert_eq!(visible_on(7), vec!["抗战"]);
    assert!(visible_on(7).contains(&"抗战".to_string()));
    assert_eq!(visible_on(8), Vec::<String>::new()); // 抗战 ends July 7
    assert!(visible_on(23).contains(&"初伏".to_string()));
    assert!(!visible_on(25).contains(&"初伏".to_string())); // 初伏 ends July 24 inclusive
}
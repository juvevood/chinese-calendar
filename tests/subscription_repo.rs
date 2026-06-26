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
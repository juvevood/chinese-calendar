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
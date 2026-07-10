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
    assert_eq!(count, 3);

    // Verify all three default subscription URLs exist
    let urls: Vec<String> = conn
        .prepare("SELECT url FROM subscriptions ORDER BY url")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .filter_map(Result::ok)
        .collect();

    assert!(urls.iter().any(|u| u.contains("ChinaCalendar")));
    assert!(urls.iter().any(|u| u.contains("holiday.ics")));
    assert!(urls.iter().any(|u| u.contains("almanac.ics")));
}

#[test]
fn init_schema_is_idempotent() {
    let conn = Connection::open_in_memory().unwrap();
    init_schema(&conn).unwrap();
    init_schema(&conn).unwrap(); // must not fail
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM subscriptions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 3);
}

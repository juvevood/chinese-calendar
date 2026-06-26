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

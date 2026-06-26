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
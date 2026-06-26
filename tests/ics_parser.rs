use chinese_calendar::ics::parser::parse_ics;
use chrono::NaiveDate;

fn basic_ics(events: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Test//EN\r\n{events}END:VCALENDAR\r\n",
    )
}

fn ev(uid: &str, summary: &str, dtstart: &str) -> String {
    format!(
        "BEGIN:VEVENT\r\nUID:{uid}\r\nSUMMARY:{summary}\r\nDTSTART;VALUE=DATE:{dtstart}\r\nEND:VEVENT\r\n",
    )
}

#[test]
fn parses_single_all_day_event() {
    let ics = basic_ics(&ev("e1", "元旦", "20260101"));
    let out = parse_ics(&ics).unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].summary, "元旦");
    assert_eq!(out[0].start_date, NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    assert!(out[0].all_day);
}

#[test]
fn parses_multiple_events() {
    let ics = basic_ics(&format!(
        "{}{}",
        ev("e1", "A", "20260601"),
        ev("e2", "B", "20260602")
    ));
    let out = parse_ics(&ics).unwrap();
    assert_eq!(out.len(), 2);
}

#[test]
fn skips_event_without_dtstart() {
    let broken = "BEGIN:VEVENT\r\nUID:x\r\nSUMMARY:no dt\r\nEND:VEVENT\r\n";
    let ics = basic_ics(broken);
    let out = parse_ics(&ics).unwrap();
    assert_eq!(out.len(), 0);
}

#[test]
fn parses_event_with_dtend() {
    let e = "BEGIN:VEVENT\r\nUID:e1\r\nSUMMARY:range\r\nDTSTART;VALUE=DATE:20260601\r\nDTEND;VALUE=DATE:20260603\r\nEND:VEVENT\r\n";
    let ics = basic_ics(e);
    let out = parse_ics(&ics).unwrap();
    assert_eq!(out[0].end_date, Some(NaiveDate::from_ymd_opt(2026, 6, 3).unwrap()));
}

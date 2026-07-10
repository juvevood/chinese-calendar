use chinese_calendar::ics::parser::parse_ics;

const REAL_ICS: &str = include_str!("fixtures/real.ics");

#[test]
fn smoke_real_yangh9() {
    let events = parse_ics(REAL_ICS).expect("parse");
    eprintln!("parsed {} events", events.len());
    for e in events.iter().take(8) {
        eprintln!(
            "  {} -> {:?}  {:?}",
            e.start_date,
            e.end_date,
            e.summary.chars().take(40).collect::<String>()
        );
    }
    assert!(!events.is_empty(), "expected at least one event from real ICS");
}

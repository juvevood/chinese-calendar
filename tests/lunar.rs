use chinese_calendar::lunar::lunar_for_date;
use chrono::NaiveDate;

#[test]
fn lunar_for_2025_spring_festival() {
    let info = lunar_for_date(NaiveDate::from_ymd_opt(2025, 1, 29).unwrap());
    // Chinese New Year 2025 = 农历正月初一, year 乙巳.
    assert_eq!(info.lunar_month, 1);
    assert_eq!(info.lunar_day, 1);
    assert!(!info.is_leap_month);
    assert_eq!(info.ganzhi_year, "乙巳");
}

#[test]
fn solar_term_at_spring_equinox_2026() {
    let info = lunar_for_date(NaiveDate::from_ymd_opt(2026, 3, 20).unwrap());
    assert_eq!(info.solar_term.as_deref(), Some("春分"));
}

#[test]
fn no_solar_term_on_a_normal_day() {
    let info = lunar_for_date(NaiveDate::from_ymd_opt(2026, 3, 21).unwrap());
    assert_eq!(info.solar_term, None);
}

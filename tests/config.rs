use chinese_calendar::config::{data_dir, Config, ViewMode};
use std::path::PathBuf;

#[test]
fn data_dir_is_under_app_name() {
    let dir = data_dir();
    let s = dir.to_string_lossy();
    assert!(s.contains("chinese-calendar"), "got: {}", s);
}

#[test]
fn default_config_round_trips_via_json() {
    let c = Config::default();
    let s = serde_json::to_string(&c).unwrap();
    let back: Config = serde_json::from_str(&s).unwrap();
    assert_eq!(back.current_view, ViewMode::Month);
    assert!(back.last_viewed_date.is_none());
}
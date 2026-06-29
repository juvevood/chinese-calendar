//! Month-grid view. Renders a 7×6 calendar with the day number, a lunar
//! overlay (`X月` on lunar day 1, otherwise `X日` or the 24-term name), and
//! up to two event chips per cell (one local memo, one imported holiday).
//! Clicking a cell selects that day and switches the app to day view.

use crate::app::App;
use crate::lunar::lunar_for_date;
use chrono::{Datelike, NaiveDate};
use egui::{Color32, RichText, Ui};

pub fn show(ui: &mut Ui, app: &mut App) {
    let view_year = app.view.year;
    let view_month = app.view.month;
    let first = NaiveDate::from_ymd_opt(view_year, view_month, 1).unwrap();
    let first_weekday = first.weekday().num_days_from_monday(); // 0..6
    let days_in_month: i32 = if view_month == 12 {
        NaiveDate::from_ymd_opt(view_year + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(view_year, view_month + 1, 1).unwrap()
    }
    .signed_duration_since(first)
    .num_days() as i32;

    let events = crate::data::event::EventRepo::new(&app.conn)
        .list_for_month(view_year, view_month)
        .unwrap_or_default();
    let imported = crate::data::subscription::SubscriptionRepo::new(&app.conn)
        .list_imported_for_month(view_year, view_month)
        .unwrap_or_default();

    ui.heading(format!("{} 年 {} 月", view_year, view_month));
    ui.horizontal(|ui| {
        for h in ["一", "二", "三", "四", "五", "六", "日"] {
            ui.allocate_ui(egui::vec2(80.0, 20.0), |ui| ui.strong(h));
        }
    });
    ui.separator();

    let mut day_counter = 1 - first_weekday as i32;
    for _row in 0..6 {
        ui.horizontal(|ui| {
            for _col in 0..7 {
                if day_counter < 1 || day_counter > days_in_month {
                    ui.allocate_ui(egui::vec2(80.0, 70.0), |ui| {
                        ui.label("");
                    });
                } else {
                    let d = NaiveDate::from_ymd_opt(view_year, view_month, day_counter as u32).unwrap();
                    // Brief calls this `is_today` but the comparison is against
                    // `app.view.selected`; rename for clarity.
                    let is_selected = Some(d) == app.view.selected;
                    let bg = if is_selected {
                        Color32::from_rgb(220, 235, 255)
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.allocate_ui(egui::vec2(80.0, 70.0), |ui| {
                        egui::Frame::none().fill(bg).show(ui, |ui| {
                            let lunar = lunar_for_date(d);
                            let sub_text = if lunar.lunar_day == 1 {
                                format!("{}月", lunar.lunar_month)
                            } else if lunar.solar_term.is_some() {
                                lunar.solar_term.clone().unwrap_or_default()
                            } else {
                                format!("{}日", lunar.lunar_day)
                            };
                            let resp = ui.button(
                                RichText::new(format!("{}\n{}", d.day(), sub_text)).size(13.0),
                            );
                            if resp.clicked() {
                                app.view.selected = Some(d);
                                app.config.current_view = crate::config::ViewMode::Day;
                            }
                            let ev_local: Vec<&crate::data::event::Event> =
                                events.iter().filter(|e| e.date == d).collect();
                            for e in ev_local.iter().take(2) {
                                ui.label(
                                    RichText::new(&e.title)
                                        .color(Color32::from_rgb(220, 120, 0))
                                        .size(11.0),
                                );
                            }
                            let ev_imp: Vec<&crate::data::subscription::ImportedEvent> =
                                imported.iter().filter(|e| e.start_date == d).collect();
                            let taken = ev_local.len().min(2);
                            for e in ev_imp.iter().take(2 - taken) {
                                ui.label(
                                    RichText::new(&e.summary)
                                        .color(Color32::from_rgb(40, 100, 200))
                                        .size(11.0),
                                );
                            }
                        });
                    });
                }
                day_counter += 1;
            }
        });
    }
}

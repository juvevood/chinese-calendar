//! Day-detail view. Shows the selected date's Gregorian + lunar date, plus
//! any local memos and imported holidays active on that day. The "+ 新建备忘"
//! button opens a `DialogState::Create` for the day's date. Per-row 编辑 / 删除
//! buttons open `Edit` or call `EventRepo::delete` directly.

use crate::app::{App, DialogState};
use crate::data::event::{Event, EventRepo, RepeatKind};
use crate::lunar::lunar_for_date;
use crate::theme;
use chrono::{Datelike, Local};
use egui::{RichText, Ui};

pub fn show(ui: &mut Ui, app: &mut App) {
    let selected = app
        .view
        .selected
        .unwrap_or_else(|| Local::now().date_naive());
    app.view.selected = Some(selected);

    let lunar = lunar_for_date(selected);
    ui.heading(format!(
        "{} 年 {} 月 {} 日  农历 {}{}月{}",
        selected.year(),
        selected.month(),
        selected.day(),
        if lunar.is_leap_month { "闰" } else { "" },
        lunar.lunar_month,
        lunar.lunar_day,
    ));
    if let Some(t) = &lunar.solar_term {
        ui.label(
            RichText::new(format!("节气: {}", t)).color(theme::ACCENT_SOLAR_TERM).strong(),
        );
    }
    ui.separator();

    // Local memos: list_for_month expands yearly/monthly repeats but we then
    // filter to exactly the selected date so single-day rows match.
    let events: Vec<Event> = EventRepo::new(&app.conn)
        .list_for_month(selected.year(), selected.month())
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.date == selected)
        .collect();

    // Imported holidays: any whose [start_date, end_date) range contains
    // `selected`. Per RFC 5545, all-day DTEND is exclusive, so a 1-day event
    // has end_date = start_date + 1 day and is shown only on its single day.
    let imported = crate::data::subscription::SubscriptionRepo::new(&app.conn)
        .list_imported_for_month(selected.year(), selected.month())
        .unwrap_or_default()
        .into_iter()
        .filter(|e| {
            let excl = e
                .end_date
                .unwrap_or_else(|| e.start_date.succ_opt().unwrap_or(selected));
            e.start_date <= selected && selected < excl
        })
        .collect::<Vec<_>>();

    if ui.button("+ 新建备忘").clicked() {
        let now = chrono::Utc::now().timestamp();
        app.dialog = Some(DialogState::Create {
            draft: Event {
                id: None,
                title: String::new(),
                note: String::new(),
                date: selected,
                repeat_kind: RepeatKind::None,
                created_at: now,
                updated_at: now,
            },
        });
    }

    ui.add_space(8.0);
    ui.label(RichText::new("本地备忘").strong());
    if events.is_empty() {
        ui.label("（无）");
    } else {
        for e in &events {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&e.title).strong());
                ui.label(match e.repeat_kind {
                    RepeatKind::None => "",
                    RepeatKind::Yearly => " (每年)",
                    RepeatKind::Monthly => " (每月)",
                });
                if ui.button("编辑").clicked() {
                    // list_for_month always carries Some(id); safe to unwrap.
                    let id = e.id.expect("event from list_for_month has id");
                    app.dialog = Some(DialogState::Edit {
                        original_id: id,
                        draft: e.clone(),
                    });
                }
                if ui.button("删除").clicked() {
                    let id = e.id.expect("event from list_for_month has id");
                    let _ = EventRepo::new(&app.conn).delete(id);
                }
            });
            if !e.note.is_empty() {
                ui.label(&e.note);
            }
        }
    }

    ui.add_space(8.0);
    ui.label(RichText::new("订阅事件").strong());
    if imported.is_empty() {
        ui.label("（无）");
    } else {
        for e in &imported {
            ui.label(&e.summary);
            if !e.description.is_empty() {
                ui.label(&e.description);
            }
        }
    }
}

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
    let visuals = ui.style().visuals.clone();

    let grid_width: f32 = 88.0 * 7.0; // 616.0
    let available = ui.available_width();
    let width = grid_width.min(available);

    ui.vertical(|ui| {
        ui.set_max_width(width);

        // ── Header Section with Modern Typography ─────────────────────────────
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            // Large day digit
            ui.label(
                RichText::new(selected.day().to_string())
                    .size(46.0)
                    .strong()
                    .color(theme::ACCENT_SOLAR_TERM),
            );
            ui.add_space(12.0);
            
            ui.vertical(|ui| {
                // Month and Year
                ui.label(
                    RichText::new(format!("{} 年 {} 月", selected.year(), selected.month()))
                        .size(13.0)
                        .color(visuals.weak_text_color()),
                );
                ui.add_space(2.0);
                
                // Lunar Date and Zodiac
                let lunar_title = format!(
                    "农历 {}{}月{}",
                    if lunar.is_leap_month { "闰" } else { "" },
                    lunar.lunar_month,
                    lunar.lunar_day,
                );
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(lunar_title)
                            .size(15.0)
                            .strong()
                            .color(visuals.text_color()),
                    );
                    if let Some(t) = &lunar.solar_term {
                        ui.add_space(8.0);
                        // Styled solar term tag
                        egui::Frame::none()
                            .fill(theme::ACCENT_SOLAR_TERM.gamma_multiply(0.15))
                            .rounding(egui::Rounding::same(4.0))
                            .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(t)
                                        .size(11.0)
                                        .strong()
                                        .color(theme::ACCENT_SOLAR_TERM),
                                );
                            });
                    }
                });
            });

            // Top-right alignment for creating a memo
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("+ 新建备忘")
                                .size(13.0)
                                .strong()
                                .color(egui::Color32::WHITE),
                        )
                        .fill(theme::ACCENT_SOLAR_TERM)
                        .rounding(egui::Rounding::same(6.0)),
                    )
                    .clicked()
                {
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
            });
        });
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(12.0);

        // Fetch data
        let events: Vec<Event> = EventRepo::new(&app.conn)
            .list_for_month(selected.year(), selected.month())
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.date == selected)
            .collect();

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

        // ── Local Memos Section ────────────────────────────────────────────────
        ui.label(RichText::new("本地备忘").size(15.0).strong().color(visuals.text_color()));
        ui.add_space(6.0);
        
        if events.is_empty() {
            ui.label(RichText::new("暂无本地备忘事项").size(13.0).color(visuals.weak_text_color()));
        } else {
            for e in &events {
                let item_bg = if visuals.dark_mode {
                    egui::Color32::from_rgb(40, 42, 50)
                } else {
                    egui::Color32::from_rgb(245, 246, 250)
                };

                egui::Frame::none()
                    .fill(item_bg)
                    .rounding(egui::Rounding::same(8.0))
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            // Styled vertical color strip for memos
                            let bar_rect = ui.allocate_exact_size(egui::Vec2::new(3.0, 18.0), egui::Sense::hover()).0;
                            ui.painter().rect_filled(bar_rect, egui::Rounding::same(1.5), theme::ACCENT_SOLAR_TERM);
                            ui.add_space(6.0);

                            ui.label(RichText::new(&e.title).size(13.5).strong().color(visuals.text_color()));
                            
                            let rep = match e.repeat_kind {
                                RepeatKind::None => "",
                                RepeatKind::Yearly => "每年重复",
                                RepeatKind::Monthly => "每月重复",
                            };
                            if !rep.is_empty() {
                                ui.add_space(8.0);
                                ui.label(RichText::new(rep).size(11.0).color(visuals.weak_text_color()));
                            }

                            // Right-aligned actions
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("删除").clicked() {
                                    let id = e.id.expect("event from list_for_month has id");
                                    let _ = EventRepo::new(&app.conn).delete(id);
                                }
                                ui.add_space(6.0);
                                if ui.button("编辑").clicked() {
                                    let id = e.id.expect("event from list_for_month has id");
                                    app.dialog = Some(DialogState::Edit {
                                        original_id: id,
                                        draft: e.clone(),
                                    });
                                }
                            });
                        });

                        if !e.note.is_empty() {
                            ui.add_space(6.0);
                            ui.label(RichText::new(&e.note).size(12.5).color(visuals.weak_text_color()));
                        }
                    });
                ui.add_space(6.0);
            }
        }

        ui.add_space(16.0);

        // ── Imported Events Section ───────────────────────────────────────────
        ui.label(RichText::new("订阅事件").size(15.0).strong().color(visuals.text_color()));
        ui.add_space(6.0);

        if imported.is_empty() {
            ui.label(RichText::new("今日无订阅事件").size(13.0).color(visuals.weak_text_color()));
        } else {
            for e in &imported {
                let item_bg = if visuals.dark_mode {
                    egui::Color32::from_rgb(34, 36, 44)
                } else {
                    egui::Color32::from_rgb(250, 250, 252)
                };
                let border_color = if visuals.dark_mode {
                    egui::Color32::from_rgb(50, 52, 62)
                } else {
                    egui::Color32::from_rgb(230, 230, 235)
                };

                egui::Frame::none()
                    .fill(item_bg)
                    .stroke(egui::Stroke::new(1.0_f32, border_color))
                    .rounding(egui::Rounding::same(8.0))
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            // Styled vertical accent bar (blue for subscriptions)
                            let bar_rect = ui.allocate_exact_size(egui::Vec2::new(3.0, 18.0), egui::Sense::hover()).0;
                            ui.painter().rect_filled(bar_rect, egui::Rounding::same(1.5), egui::Color32::from_rgb(70, 120, 230));
                            ui.add_space(6.0);

                            ui.label(RichText::new(&e.summary).size(13.5).strong().color(visuals.text_color()));
                        });

                        if !e.description.is_empty() {
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                for line in e.description.split("\\n") {
                                    let line = line.trim();
                                    if !line.is_empty() {
                                        ui.label(RichText::new(line).size(12.5).color(visuals.weak_text_color()));
                                    }
                                }
                            });
                        }
                    });
                ui.add_space(6.0);
            }
        }
    });
}

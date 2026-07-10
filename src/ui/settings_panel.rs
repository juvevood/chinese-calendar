//! Settings side-panel: lists configured ICS subscriptions with per-row
//! 立即刷新 / 删除 buttons, and the "添加订阅" form (name + URL).
//! Form buffers live on `App` (`input_name` / `input_url`) so text input
//! survives frame rebuilds — see the field doc on `App`.

use crate::app::App;
use crate::config::ThemePref;
use crate::data::subscription::{Subscription, SubscriptionRepo};
use crate::theme;
use egui::{Color32, Frame, Margin, RichText, Rounding, Ui};

pub fn show(ui: &mut Ui, app: &mut App) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.heading("系统设置");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("关闭").clicked() {
                app.settings_open = false;
            }
        });
    });
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(8.0);

    egui::ScrollArea::vertical()
        .show(ui, |ui| {
            // ── Section 1: General Settings (Theme) ───────────────────────────
            ui.label(RichText::new("通用设置").strong().size(14.0));
            ui.add_space(6.0);

            let group_fill = ui.style().visuals.faint_bg_color;
            let group_round = Rounding::same(theme::PANEL_ROUNDING);

            Frame::group(ui.style())
                .fill(group_fill)
                .rounding(group_round)
                .inner_margin(Margin::same(10.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(RichText::new("外观主题").size(12.0).weak());
                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        let mut current = app.config.theme_pref;
                        let mut changed = false;

                        // Follow System
                        let system_selected = current == ThemePref::System;
                        let txt_sys = RichText::new("🖥 系统").size(12.0).color(
                            if system_selected { Color32::WHITE } else { ui.style().visuals.text_color() }
                        );
                        let btn_sys = egui::Button::new(txt_sys)
                            .fill(if system_selected { theme::ACCENT_SOLAR_TERM } else { ui.style().visuals.widgets.inactive.bg_fill })
                            .rounding(Rounding::same(6.0));
                        if ui.add(btn_sys).clicked() {
                            current = ThemePref::System;
                            changed = true;
                        }

                        // Light Mode
                        let light_selected = current == ThemePref::Light;
                        let txt_light = RichText::new("☀ 浅色").size(12.0).color(
                            if light_selected { Color32::WHITE } else { ui.style().visuals.text_color() }
                        );
                        let btn_light = egui::Button::new(txt_light)
                            .fill(if light_selected { theme::ACCENT_SOLAR_TERM } else { ui.style().visuals.widgets.inactive.bg_fill })
                            .rounding(Rounding::same(6.0));
                        if ui.add(btn_light).clicked() {
                            current = ThemePref::Light;
                            changed = true;
                        }

                        // Dark Mode
                        let dark_selected = current == ThemePref::Dark;
                        let txt_dark = RichText::new("🌙 深色").size(12.0).color(
                            if dark_selected { Color32::WHITE } else { ui.style().visuals.text_color() }
                        );
                        let btn_dark = egui::Button::new(txt_dark)
                            .fill(if dark_selected { theme::ACCENT_SOLAR_TERM } else { ui.style().visuals.widgets.inactive.bg_fill })
                            .rounding(Rounding::same(6.0));
                        if ui.add(btn_dark).clicked() {
                            current = ThemePref::Dark;
                            changed = true;
                        }

                        if changed {
                            app.config.theme_pref = current;
                            let pref: egui::ThemePreference = current.into();
                            ui.ctx().set_theme(pref);
                            crate::theme::apply(ui.ctx());
                        }
                    });
                });

            ui.add_space(14.0);
            ui.separator();
            ui.add_space(10.0);

            // ── Section 2: Subscription List ──────────────────────────────────
            ui.label(RichText::new("订阅管理").strong().size(14.0));
            ui.add_space(8.0);

            let subs = SubscriptionRepo::new(&app.conn).list().unwrap_or_default();
            let mut to_delete: Option<i64> = None;
            let mut to_fetch: Option<i64> = None;

            for s in &subs {
                let is_default = s.name == "中国节假日"
                    || s.name == "法定节假日与补班"
                    || s.name == "老黄历"
                    || s.url == "https://yangh9.github.io/ChinaCalendar/calendar.ics"
                    || s.url == "https://cal.bboy.app/holiday.ics"
                    || s.url == "https://cal.bboy.app/almanac.ics";

                Frame::group(ui.style())
                    .fill(group_fill)
                    .rounding(group_round)
                    .inner_margin(Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            // Left indicator strip
                            let indicator_color = if is_default {
                                theme::ACCENT_SOLAR_TERM
                            } else {
                                Color32::from_rgb(70, 120, 230)
                            };
                            let bar_rect = ui.allocate_exact_size(egui::Vec2::new(3.0, 16.0), egui::Sense::hover()).0;
                            ui.painter().rect_filled(bar_rect, Rounding::same(1.5), indicator_color);
                            ui.add_space(6.0);

                            ui.label(RichText::new(&s.name).strong().size(13.0));

                            if is_default {
                                ui.add_space(4.0);
                                Frame::none()
                                    .fill(ui.style().visuals.widgets.inactive.bg_fill)
                                    .rounding(Rounding::same(4.0))
                                    .inner_margin(Margin::symmetric(5.0, 1.0))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("默认").size(9.0).weak());
                                    });
                            }
                        });
                        ui.add_space(4.0);

                        ui.label(RichText::new(&s.url).small().weak());
                        
                        let fetched = s
                            .last_fetch_at
                            .map(|t| {
                                chrono::DateTime::from_timestamp(t, 0)
                                    .map(|dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string())
                                    .unwrap_or_else(|| "?".into())
                            })
                            .unwrap_or_else(|| "从未".into());
                        ui.label(RichText::new(format!("上次刷新: {}", fetched)).small().weak());
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            let btn_ref = egui::Button::new("立即刷新")
                                .fill(theme::ACCENT_SOLAR_TERM.gamma_multiply(0.15))
                                .rounding(Rounding::same(4.0));
                            if ui.add(btn_ref).clicked() {
                                to_fetch = s.id;
                            }

                            if is_default {
                                ui.add_enabled(false, egui::Button::new("删除 🔒").rounding(Rounding::same(4.0)));
                            } else {
                                let btn_del = egui::Button::new(RichText::new("删除").color(Color32::from_rgb(210, 50, 45)))
                                    .fill(Color32::from_rgb(210, 50, 45).gamma_multiply(0.1))
                                    .rounding(Rounding::same(4.0));
                                if ui.add(btn_del).clicked() {
                                    to_delete = s.id;
                                }
                            }
                        });
                    });
                ui.add_space(6.0);
            }

            if let Some(id) = to_delete {
                let _ = SubscriptionRepo::new(&app.conn).delete(id);
            }
            if let Some(id) = to_fetch {
                app.trigger_fetch(id);
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(10.0);

            // ── Section 3: Add Subscription Form ──────────────────────────────
            ui.label(RichText::new("添加订阅").strong().size(14.0));
            ui.add_space(6.0);

            Frame::group(ui.style())
                .fill(group_fill)
                .rounding(group_round)
                .inner_margin(Margin::same(10.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.label(RichText::new("订阅名称").small().weak());
                        ui.add_space(2.0);
                        ui.text_edit_singleline(&mut app.input_name);
                    });
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("链接 (URL)").small().weak());
                        ui.add_space(2.0);
                        ui.text_edit_singleline(&mut app.input_url);
                    });
                    ui.add_space(10.0);

                    let can_add = !app.input_name.is_empty() && !app.input_url.is_empty();
                    let add_btn = egui::Button::new(RichText::new("添加").strong().color(Color32::WHITE))
                        .fill(theme::ACCENT_SOLAR_TERM)
                        .rounding(Rounding::same(6.0));

                    ui.add_enabled_ui(can_add, |ui| {
                        if ui.add_sized([ui.available_width(), 28.0], add_btn).clicked() {
                            let name = std::mem::take(&mut app.input_name);
                            let url = std::mem::take(&mut app.input_url);
                            let _ = SubscriptionRepo::new(&app.conn).create(&Subscription {
                                id: None,
                                name,
                                url,
                                last_fetch_at: None,
                                etag: None,
                            });
                        }
                    });
                });
            ui.add_space(10.0);
        });
}

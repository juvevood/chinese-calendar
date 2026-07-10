//! Settings side-panel: lists configured ICS subscriptions with per-row
//! 立即刷新 / 删除 buttons, and the "添加订阅" form (name + URL).
//! Form buffers live on `App` (`input_name` / `input_url`) so text input
//! survives frame rebuilds — see the field doc on `App`.

use crate::app::App;
use crate::data::subscription::{Subscription, SubscriptionRepo};
use crate::theme;
use egui::{Frame, RichText, Rounding, Ui};

pub fn show(ui: &mut Ui, app: &mut App) {
    ui.add_space(4.0);
    ui.heading("订阅");
    ui.add_space(2.0);

    let subs = SubscriptionRepo::new(&app.conn).list().unwrap_or_default();
    let mut to_delete: Option<i64> = None;
    let mut to_fetch: Option<i64> = None;
    let group_fill = ui.style().visuals.faint_bg_color;
    let group_round = Rounding::same(theme::PANEL_ROUNDING);
    for s in &subs {
        Frame::group(ui.style())
            .fill(group_fill)
            .rounding(group_round)
            .inner_margin(egui::Margin::same(8.0))
            .show(ui, |ui| {
                ui.label(RichText::new(&s.name).strong());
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
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    if ui.button("立即刷新").clicked() {
                        to_fetch = s.id;
                    }
                    if ui.button("删除").clicked() {
                        to_delete = s.id;
                    }
                });
            });
        ui.add_space(4.0);
    }
    if let Some(id) = to_delete {
        let _ = SubscriptionRepo::new(&app.conn).delete(id);
    }
    if let Some(id) = to_fetch {
        app.trigger_fetch(id);
    }

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(6.0);
    ui.label(RichText::new("添加订阅").strong());
    ui.add_space(4.0);
    ui.vertical(|ui| {
        ui.label(RichText::new("名称").small().weak());
        ui.text_edit_singleline(&mut app.input_name);
    });
    ui.add_space(2.0);
    ui.vertical(|ui| {
        ui.label(RichText::new("URL").small().weak());
        ui.text_edit_singleline(&mut app.input_url);
    });
    ui.add_space(4.0);
    if ui.button("添加").clicked() && !app.input_name.is_empty() && !app.input_url.is_empty() {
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
}

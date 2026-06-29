//! Settings side-panel: lists configured ICS subscriptions with per-row
//! 立即刷新 / 删除 buttons, and the "添加订阅" form (name + URL).
//! Form buffers live on `App` (`input_name` / `input_url`) so text input
//! survives frame rebuilds — see the field doc on `App`.

use crate::app::App;
use crate::data::subscription::{Subscription, SubscriptionRepo};
use egui::Ui;

pub fn show(ui: &mut Ui, app: &mut App) {
    ui.heading("订阅");
    ui.separator();

    let subs = SubscriptionRepo::new(&app.conn).list().unwrap_or_default();
    let mut to_delete: Option<i64> = None;
    let mut to_fetch: Option<i64> = None;
    for s in &subs {
        ui.group(|ui| {
            ui.label(format!("名称: {}", s.name));
            ui.label(format!("URL: {}", s.url));
            let fetched = s
                .last_fetch_at
                .map(|t| {
                    chrono::DateTime::from_timestamp(t, 0)
                        .map(|dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string())
                        .unwrap_or_else(|| "?".into())
                })
                .unwrap_or_else(|| "从未".into());
            ui.label(format!("上次刷新: {}", fetched));
            ui.horizontal(|ui| {
                if ui.button("立即刷新").clicked() {
                    to_fetch = s.id;
                }
                if ui.button("删除").clicked() {
                    to_delete = s.id;
                }
            });
        });
    }
    if let Some(id) = to_delete {
        let _ = SubscriptionRepo::new(&app.conn).delete(id);
    }
    if let Some(id) = to_fetch {
        app.trigger_fetch(id);
    }

    ui.separator();
    ui.label("添加订阅");
    ui.horizontal(|ui| {
        ui.label("名称");
        ui.text_edit_singleline(&mut app.input_name);
    });
    ui.horizontal(|ui| {
        ui.label("URL");
        ui.text_edit_singleline(&mut app.input_url);
    });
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

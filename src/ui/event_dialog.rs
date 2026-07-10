//! Modal create/edit-event dialog. Renders an `egui::Window` with title,
//! date (via the egui_extras datepicker), note, and repeat-kind form.
//! 保存 calls `EventRepo::create` (Create branch) or `update` (Edit
//! branch); 删除 only appears in Edit and calls `delete`. Closing the
//! window sets `app.dialog = None`.

use crate::app::{App, DialogState};
use crate::data::event::{EventRepo, RepeatKind};
use egui::{Context, Window};

pub fn show(ctx: &Context, app: &mut App, dlg: DialogState) {
    let mut open = true;
    let mut should_close = false;
    let mut should_delete = false;
    let mut save_clicked = false;

    let title = match &dlg {
        DialogState::Create { .. } => "新建备忘",
        DialogState::Edit { .. } => "编辑备忘",
    };

    let mut draft = match &dlg {
        DialogState::Create { draft } | DialogState::Edit { draft, .. } => draft.clone(),
    };

    Window::new(title)
        .open(&mut open)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("标题");
                ui.text_edit_singleline(&mut draft.title);
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("日期");
                ui.add(egui_extras::DatePickerButton::new(&mut draft.date));
            });
            ui.add_space(4.0);
            ui.label("备注");
            ui.text_edit_multiline(&mut draft.note);

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label("重复");
                ui.radio_value(&mut draft.repeat_kind, RepeatKind::None, "无");
                ui.radio_value(&mut draft.repeat_kind, RepeatKind::Yearly, "每年");
                ui.radio_value(&mut draft.repeat_kind, RepeatKind::Monthly, "每月");
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("保存").clicked() {
                    save_clicked = true;
                    should_close = true;
                }
                if ui.button("取消").clicked() {
                    should_close = true;
                }
                if matches!(dlg, DialogState::Edit { .. }) {
                    if ui.button("删除").clicked() {
                        should_delete = true;
                        should_close = true;
                    }
                }
            });
        });

    if !open || should_close {
        app.dialog = None;
    }
    if save_clicked {
        let repo = EventRepo::new(&app.conn);
        match dlg {
            DialogState::Create { .. } => {
                let _ = repo.create(&draft);
            }
            DialogState::Edit { original_id, .. } => {
                let mut d = draft;
                d.id = Some(original_id);
                let _ = repo.update(&d);
            }
        }
    }
    if should_delete {
        if let DialogState::Edit { original_id, .. } = dlg {
            let _ = EventRepo::new(&app.conn).delete(original_id);
        }
    }
}

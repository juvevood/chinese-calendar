//! Modal create/edit-event dialog. Renders an `egui::Window` with title,
//! date (via the egui_extras datepicker), note, and repeat-kind form.
//! 保存 calls `EventRepo::create` (Create branch) or `update` (Edit
//! branch); 删除 only appears in Edit and calls `delete`. Closing the
//! window sets `app.dialog = None`.

use crate::app::{App, DialogState};
use crate::data::event::{EventRepo, RepeatKind};
use egui::{Context, Window};

/// Modal create/edit-event dialog. Renders an `egui::Window` with title,
/// date (via the egui_extras datepicker), note, and repeat-kind form.
/// 保存 calls `EventRepo::create` (Create branch) or `update` (Edit
/// branch); 删除 only appears in Edit and calls `delete`. Closing the
/// window sets `app.dialog = None`.
///
/// IMPORTANT: text inputs edit `app.dialog`'s `Event` in place every
/// frame. Cloning the draft into a local `mut` variable would discard
/// the user's keystrokes, since the local is rebuilt from the App state
/// each frame and never written back. See `App::update`'s dialog branch
/// for how `app.dialog.clone()` is passed in only as a borrow of the
/// current state.
pub fn show(ctx: &Context, app: &mut App) {
    // Borrow the dialog slot so we can update it in place. If the user
    // closes the window we set `app.dialog = None` at the end.
    let Some(dlg_ref) = app.dialog.as_mut() else {
        return;
    };

    // Force enable IME on the window to allow CJK character input
    ctx.send_viewport_cmd(egui::viewport::ViewportCommand::IMEAllowed(true));

    let mut open = true;
    let mut should_close = false;
    let mut should_delete = false;
    let mut save_clicked = false;

    let title = match &dlg_ref {
        DialogState::Create { .. } => "新建备忘",
        DialogState::Edit { .. } => "编辑备忘",
    };

    // Borrow each field as a separate `&mut` so we can edit text widgets
    // without taking a `&mut` on the whole `DialogState` (which would
    // require `mem::replace` dances when matching on the enum).
    let (draft, original_id) = match dlg_ref {
        DialogState::Create { draft } => (draft, None),
        DialogState::Edit { original_id, draft } => (draft, Some(*original_id)),
    };
    let is_edit = original_id.is_some();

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
                if is_edit {
                    if ui.button("删除").clicked() {
                        should_delete = true;
                        should_close = true;
                    }
                }
            });
        });

    // Take the draft out of the dialog slot so we can persist it; the
    // text widgets above already wrote into the same `Event` via `draft`.
    if save_clicked {
        let saved = match app.dialog.take() {
            Some(DialogState::Create { draft }) => draft,
            Some(DialogState::Edit { draft, .. }) => draft,
            None => return,
        };
        let repo = EventRepo::new(&app.conn);
        if let Some(id) = original_id {
            let mut d = saved;
            d.id = Some(id);
            let _ = repo.update(&d);
        } else {
            let _ = repo.create(&saved);
        }
        // dialog already taken above — no need to clear again
        return;
    }

    if should_delete {
        if let Some(id) = original_id {
            let _ = EventRepo::new(&app.conn).delete(id);
        }
        app.dialog = None;
        return;
    }

    if !open || should_close {
        app.dialog = None;
    }
}

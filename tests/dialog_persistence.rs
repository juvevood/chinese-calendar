//! Regression test for the new-memo dialog input bug.
//!
//! Bug history: `event_dialog::show` cloned `DialogState`'s draft into a
//! local `let mut draft` every frame, so any keystroke the user typed was
//! dropped on the next redraw. The fix mutates `app.dialog` in place, so
//! this test simulates "user types a title" by mutating the draft stored
//! on a `DialogState` and confirms the change survives the
//! take-on-save handoff to `EventRepo::create`.

use chrono::NaiveDate;
use chinese_calendar::app::DialogState;
use chinese_calendar::data::event::{Event, EventRepo, RepeatKind};
use chinese_calendar::data::init_schema;
use rusqlite::Connection;

fn fresh_conn() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    init_schema(&c).unwrap();
    c
}

#[test]
fn dialog_draft_mutations_persist_across_frames() {
    // Simulate the App holding an open create-dialog and a single redraw
    // mutating the draft in place (the way `event_dialog::show` now does).
    let mut dlg = DialogState::Create {
        draft: Event {
            id: None,
            title: String::new(),
            note: String::new(),
            date: NaiveDate::from_ymd_opt(2026, 7, 10).unwrap(),
            repeat_kind: RepeatKind::None,
            created_at: 0,
            updated_at: 0,
        },
    };

    // "Frame 1": user types into the title.
    if let DialogState::Create { draft } = &mut dlg {
        draft.title.push_str("hello");
        draft.note.push_str("first line\nsecond line");
    }

    // "Frame 2": user adds more text. Old code would have rebuilt the
    // dialog from the App's stored draft and lost the typing. New code
    // mutates the same `Event` so the text accumulates.
    if let DialogState::Create { draft } = &mut dlg {
        draft.title.push_str(" world");
        draft.repeat_kind = RepeatKind::Yearly;
    }

    // Save handoff: take the draft and persist via EventRepo, the way
    // event_dialog::show does after a 保存 click.
    let conn = fresh_conn();
    let saved = match dlg {
        DialogState::Create { draft } => draft,
        DialogState::Edit { draft, .. } => draft,
    };
    let id = EventRepo::new(&conn).create(&saved).unwrap();

    let loaded = EventRepo::new(&conn).get(id).unwrap();
    assert_eq!(loaded.title, "hello world");
    assert_eq!(loaded.note, "first line\nsecond line");
    assert_eq!(loaded.repeat_kind, RepeatKind::Yearly);
    assert_eq!(loaded.date, NaiveDate::from_ymd_opt(2026, 7, 10).unwrap());
}

#[test]
fn edit_dialog_draft_mutations_persist_across_frames() {
    // Same regression but for the edit branch: the in-place mutation must
    // also pick up the original_id so update() targets the right row.
    let conn = fresh_conn();
    let repo = EventRepo::new(&conn);
    let id = repo
        .create(&Event {
            id: None,
            title: "old".into(),
            note: String::new(),
            date: NaiveDate::from_ymd_opt(2026, 7, 10).unwrap(),
            repeat_kind: RepeatKind::None,
            created_at: 0,
            updated_at: 0,
        })
        .unwrap();

    let mut dlg = DialogState::Edit {
        original_id: id,
        draft: repo.get(id).unwrap(),
    };

    // "Frame 1": user edits the title.
    if let DialogState::Edit { draft, .. } = &mut dlg {
        draft.title.clear();
        draft.title.push_str("new title");
    }

    // Save handoff.
    let (saved, original_id) = match dlg {
        DialogState::Edit { draft, original_id } => (draft, original_id),
        DialogState::Create { draft } => (draft, -1),
    };
    let mut d = saved;
    d.id = Some(original_id);
    repo.update(&d).unwrap();

    let loaded = repo.get(id).unwrap();
    assert_eq!(loaded.title, "new title");
}
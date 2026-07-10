//! Month-grid view. Renders a 7×6 calendar with the day number, a lunar
//! overlay (`X月` on lunar day 1, otherwise `X日` or the 24-term name), and
//! up to two event chips per cell (one local memo, one imported holiday).
//! Clicking a cell selects that day and switches the app to day view.
//!
//! Cells are drawn via `Frame::paint(rect)` + `ui.painter().text(...)` so
//! we get full control over per-state colours (today border, weekend
//! digit tint, solar-term accent) instead of relying on a stock button.

use crate::app::App;
use crate::config::ViewMode;
use crate::data::event::Event;
use crate::data::subscription::ImportedEvent;
use crate::lunar::{lunar_for_date, LunarInfo};
use crate::theme;
use chrono::{Datelike, Local, NaiveDate, Weekday};
use egui::{
    pos2, Align2, Color32, FontId, Frame, Pos2, Rect, Response, Rounding, Sense, Stroke, Ui, Vec2,
};

/// One calendar cell's screen footprint. Slightly wider than tall gives
/// the longer Chinese lunar subtitle room to breathe.
const CELL_SIZE: Vec2 = Vec2::new(82.0, 74.0);

/// Vertical inset for the day digit (top-left).
const DIGIT_OFFSET: Vec2 = Vec2::new(8.0, 4.0);
/// Vertical inset for the lunar sub-text.
const SUB_OFFSET: Vec2 = Vec2::new(8.0, 28.0);
/// First event-chip row baseline.
const EVENT_TOP: f32 = 42.0;
/// Per-row advance for subsequent event chips.
const EVENT_ROW_HEIGHT: f32 = 13.0;
const DIGIT_FONT_SIZE: f32 = 17.0;
const SUB_FONT_SIZE: f32 = 11.0;
const EVENT_FONT_SIZE: f32 = 10.0;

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

    let today = Local::now().date_naive();

    // Title row.
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.strong(format!("{} 年 {} 月", view_year, view_month));
    });
    ui.add_space(2.0);

    // Weekday header (一 二 三 … 日), aligned with cells below.
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (col, label) in ["一", "二", "三", "四", "五", "六", "日"].iter().enumerate() {
            let is_weekend_col = col == 5 || col == 6;
            let color = if is_weekend_col {
                theme::WEEKEND_TINT
            } else {
                ui.style().visuals.text_color()
            };
            let cell_origin = ui.cursor().min;
            let rect = Rect::from_min_size(cell_origin, CELL_SIZE);
            ui.advance_cursor_after_rect(rect);
            ui.painter().text(
                pos2(rect.min.x + DIGIT_OFFSET.x, rect.min.y + 6.0),
                Align2::LEFT_TOP,
                *label,
                FontId::proportional(SUB_FONT_SIZE + 1.0),
                color,
            );
        }
    });
    ui.add_space(2.0);

    // Six rows of seven cells each.
    let mut day_counter = 1 - first_weekday as i32;
    for _row in 0..6 {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for _col in 0..7 {
                if day_counter < 1 || day_counter > days_in_month {
                    // Padding cell for previous/next-month spillover.
                    let rect = Rect::from_min_size(ui.cursor().min, CELL_SIZE);
                    ui.advance_cursor_after_rect(rect);
                } else {
                    let d =
                        NaiveDate::from_ymd_opt(view_year, view_month, day_counter as u32).unwrap();
                    let lunar = lunar_for_date(d);
                    let is_today = d == today;
                    let is_weekend = matches!(d.weekday(), Weekday::Sat | Weekday::Sun);
                    let is_selected = Some(d) == app.view.selected;
                    draw_cell(
                        ui,
                        app,
                        d,
                        d.day(),
                        &lunar,
                        is_today,
                        is_weekend,
                        is_selected,
                        &events,
                        &imported,
                    );
                }
                day_counter += 1;
            }
        });
        ui.add_space(2.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_cell(
    ui: &mut Ui,
    app: &mut App,
    d: NaiveDate,
    day: u32,
    lunar: &LunarInfo,
    is_today: bool,
    is_weekend: bool,
    is_selected: bool,
    events: &[Event],
    imported: &[ImportedEvent],
) {
    // Snapshot colours before mut-borrowing `ui`. Borrow checker is happy
    // here, but it isn't once we call `ui.allocate_exact_size` below.
    let visuals = ui.style().visuals.clone();
    let (rect, response) = ui.allocate_exact_size(CELL_SIZE, Sense::click());

    // Priority: hover > today > selected > base. We let hovered cells
    // flash a soft fill above whatever persistent state (today/selected)
    // is applied so dragging the cursor across the grid feels alive.
    let persistent_bg = if is_selected && is_today {
        visuals.selection.bg_fill
    } else if is_today {
        visuals.faint_bg_color
    } else if is_selected {
        visuals.selection.bg_fill
    } else {
        Color32::TRANSPARENT
    };
    let bg = if response.hovered() && !is_today && !is_selected {
        visuals.widgets.hovered.bg_fill.gamma_multiply(0.6)
    } else {
        persistent_bg
    };

    let stroke = if is_today {
        Stroke::new(2.0_f32, theme::TODAY_BORDER)
    } else if is_selected {
        Stroke::new(1.5_f32, visuals.selection.stroke.color)
    } else {
        // Subtle 1-px outline that's visible in both themes.
        Stroke::new(1.0_f32, visuals.widgets.noninteractive.bg_stroke.color)
    };

    let frame = Frame::none()
        .fill(bg)
        .rounding(Rounding::same(theme::CELL_ROUNDING))
        .stroke(stroke);
    let shape = frame.paint(rect);
    ui.painter().add(shape);

    // Day digit. Weekend digits use a softer gray so they recede slightly.
    let digit_color = if is_weekend {
        theme::WEEKEND_TINT
    } else {
        visuals.text_color()
    };
    ui.painter().text(
        rect.min + DIGIT_OFFSET,
        Align2::LEFT_TOP,
        day.to_string(),
        FontId::proportional(DIGIT_FONT_SIZE),
        digit_color,
    );

    // Lunar subtitle: red on solar terms / lunar 1st-of-month (which is
    // also treated as a sort of soft "festival" marker), weekend tint
    // when on a Saturday/Sunday cell, weak text colour otherwise.
    let sub_text = if lunar.lunar_day == 1 {
        format!("{}月", lunar.lunar_month)
    } else if lunar.solar_term.is_some() {
        lunar.solar_term.clone().unwrap_or_default()
    } else {
        format!("{}日", lunar.lunar_day)
    };
    let is_special_day = lunar.solar_term.is_some() || lunar.lunar_day == 1;
    let sub_color = if is_special_day {
        theme::ACCENT_SOLAR_TERM
    } else if is_weekend {
        theme::WEEKEND_TINT
    } else {
        visuals.weak_text_color()
    };
    ui.painter().text(
        rect.min + SUB_OFFSET,
        Align2::LEFT_TOP,
        &sub_text,
        FontId::proportional(SUB_FONT_SIZE),
        sub_color,
    );

    // Event chips: up to 2 per cell, locals first then imported to match
    // the prior ordering semantics.
    let mut y = EVENT_TOP;
    let local_on_day: Vec<&Event> = events.iter().filter(|e| e.date == d).collect();
    for e in local_on_day.iter().take(2) {
        paint_event_chip(ui, rect.min, y, &e.title, theme::ACCENT_MEMO_LOCAL);
        y += EVENT_ROW_HEIGHT;
    }
    let imported_on_day: Vec<&ImportedEvent> =
        imported.iter().filter(|e| e.start_date == d).collect();
    let remaining_slots = (2 - local_on_day.len().min(2)) as usize;
    for e in imported_on_day.iter().take(remaining_slots) {
        paint_event_chip(ui, rect.min, y, &e.summary, theme::ACCENT_MEMO_IMPORTED);
        y += EVENT_ROW_HEIGHT;
    }

    if response.clicked() {
        app.view.selected = Some(d);
        app.config.current_view = ViewMode::Day;
    }
}

fn paint_event_chip(ui: &mut Ui, cell_origin: Pos2, y_offset: f32, text: &str, color: Color32) {
    ui.painter().text(
        pos2(cell_origin.x + DIGIT_OFFSET.x, cell_origin.y + y_offset),
        Align2::LEFT_TOP,
        text,
        FontId::proportional(EVENT_FONT_SIZE),
        color,
    );
}

#[allow(dead_code)]
fn _unused_marker(_r: Response) {
    // Reserved to silence lints if Response is dropped from signatures
    // later — currently kept in the call chain for hover/click reads.
}

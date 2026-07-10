//! Month-grid view + selected-day info card.
//!
//! Layout rules:
//! * Each cell shows only the Gregorian day number + lunar subtitle.  No event chips.
//! * **Single click** → select the day (stays in month view, shows info card below).
//! * **Double click** → switch to day view.
//! * **Info card** at the bottom shows: lunar date title, ganzhi year + zodiac,
//!   宜/忌 activities (from almanac subscription), festival countdown, and a ">"
//!   arrow that also switches to day view.

use crate::app::App;
use crate::config::ViewMode;
use crate::data::subscription::{ImportedEvent, SubscriptionRepo};
use crate::lunar::{lunar_for_date, LunarInfo};
use crate::theme;
use chrono::{Datelike, Local, NaiveDate};
use egui::{
    pos2, Align2, Color32, FontId, Frame, Margin, Rect, Response, Rounding, Sense, Stroke, Ui,
    Vec2,
};

// ── Layout ────────────────────────────────────────────────────────────────────

const CELL_W: f32 = 88.0;
const CELL_H: f32 = 68.0;
const CELL_SIZE: Vec2 = Vec2::new(CELL_W, CELL_H);

const LEFT: f32 = 8.0;
const DIGIT_Y: f32 = 6.0;
const SUB_Y: f32 = 30.0;

const DIGIT_FS: f32 = 22.0;
const DIGIT_OFS: f32 = 16.0; // overflow cells
const SUB_FS: f32 = 11.0;
const BADGE_FS: f32 = 9.0;

// ── Colours ───────────────────────────────────────────────────────────────────

const RED: Color32 = Color32::from_rgb(210, 50, 45);
const BLUE: Color32 = Color32::from_rgb(70, 120, 230);
const OVERFLOW_RED: Color32 = Color32::from_rgb(210, 140, 140);
/// 休 badge colour: coral-red (same family as today border).
const HOLIDAY_RED: Color32 = Color32::from_rgb(220, 55, 50);
/// 班 badge colour: warm amber.
const WORKDAY_AMBER: Color32 = Color32::from_rgb(180, 110, 30);

/// Per-day holiday classification derived from the 法定节假日与补班 subscription.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HolidayKind {
    /// 法定节假日 — show red 「休」 badge.
    Holiday,
    /// 调休补班 — show amber 「班」 badge.
    Workday,
}

// ── Public entry ──────────────────────────────────────────────────────────────

pub fn show(ui: &mut Ui, app: &mut App) {
    let view_year = app.view.year;
    let view_month = app.view.month;
    let first = NaiveDate::from_ymd_opt(view_year, view_month, 1).unwrap();
    let first_col = first.weekday().num_days_from_monday() as i32;

    let today = Local::now().date_naive();

    // Pre-fetch imported events for this month (needed for the info card).
    // Also fetch adjacent months so overflow-day card data is available.
    let mut imported = SubscriptionRepo::new(&app.conn)
        .list_imported_for_month(view_year, view_month)
        .unwrap_or_default();
    // Fetch prev month (for the first-row overflow days).
    let (py, pm) = if view_month == 1 { (view_year - 1, 12) } else { (view_year, view_month - 1) };
    imported.extend(
        SubscriptionRepo::new(&app.conn)
            .list_imported_for_month(py, pm)
            .unwrap_or_default(),
    );
    // Fetch next month (for the last-row overflow days).
    let (ny, nm) = if view_month == 12 { (view_year + 1, 1) } else { (view_year, view_month + 1) };
    imported.extend(
        SubscriptionRepo::new(&app.conn)
            .list_imported_for_month(ny, nm)
            .unwrap_or_default(),
    );

    // Pre-fetch local events for this month (needed for red line indicators).
    use crate::data::event::EventRepo;
    let mut local_events = EventRepo::new(&app.conn)
        .list_for_month(view_year, view_month)
        .unwrap_or_default();
    local_events.extend(
        EventRepo::new(&app.conn)
            .list_for_month(py, pm)
            .unwrap_or_default(),
    );
    local_events.extend(
        EventRepo::new(&app.conn)
            .list_for_month(ny, nm)
            .unwrap_or_default(),
    );

    let mut memo_dates = std::collections::HashSet::new();
    for ev in local_events {
        memo_dates.insert(ev.date);
    }

    // Build a per-date lookup for holiday/workday classification from the
    // 法定节假日与补班 subscription (identified by its summary emoji prefix).
    use std::collections::HashMap;
    let mut holiday_map: HashMap<NaiveDate, HolidayKind> = HashMap::new();
    for ev in &imported {
        let kind = classify_holiday_event(ev);
        if let Some(k) = kind {
            holiday_map.insert(ev.start_date, k);
        }
    }

    // ── Title ────────────────────────────────────────────────────────────────
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(LEFT);
        ui.strong(format!("{} 年 {} 月", view_year, view_month));
    });
    ui.add_space(6.0);

    // ── Weekday header ────────────────────────────────────────────────────────
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (col, label) in ["一", "二", "三", "四", "五", "六", "日"].iter().enumerate() {
            let is_we = col == 5 || col == 6;
            let color = if is_we {
                RED
            } else {
                ui.style().visuals.text_color()
            };
            let origin = ui.cursor().min;
            let rect = Rect::from_min_size(origin, CELL_SIZE);
            ui.advance_cursor_after_rect(rect);
            ui.painter().text(
                pos2(origin.x + LEFT, origin.y + 4.0),
                Align2::LEFT_TOP,
                *label,
                FontId::proportional(SUB_FS + 1.0),
                color,
            );
        }
    });
    ui.add_space(4.0);

    // ── 6 × 7 grid ───────────────────────────────────────────────────────────
    let mut day_offset: i32 = -first_col;
    let mut goto_day = false; // double-click triggered during grid rendering

    for _row in 0..6 {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for col in 0..7i32 {
                let is_weekend_col = col == 5 || col == 6;
                let d = first + chrono::Duration::days(day_offset as i64);
                let in_month = d.month() == view_month && d.year() == view_year;
                let is_today = d == today;
                let is_selected = Some(d) == app.view.selected;
                let lunar = lunar_for_date(d);

                let hkind = holiday_map.get(&d).copied();
                let has_memo = memo_dates.contains(&d);
                let action = draw_cell(
                    ui,
                    d,
                    &lunar,
                    in_month,
                    is_today,
                    is_weekend_col,
                    is_selected,
                    hkind,
                    has_memo,
                );
                match action {
                    CellAction::Select => {
                        app.view.selected = Some(d);
                        // If the user clicked an overflow day (prev/next month),
                        // navigate the calendar view to that day's month so the
                        // title and grid update correctly.
                        if !in_month {
                            app.view.year = d.year();
                            app.view.month = d.month();
                        }
                    }
                    CellAction::OpenDay => {
                        app.view.selected = Some(d);
                        if !in_month {
                            app.view.year = d.year();
                            app.view.month = d.month();
                        }
                        goto_day = true;
                    }
                    CellAction::None => {}
                }
                day_offset += 1;
            }
        });
        ui.add_space(0.0);
    }

    if goto_day {
        app.config.current_view = ViewMode::Day;
        return;
    }

    // ── Bottom info card ──────────────────────────────────────────────────────
    if let Some(sel) = app.view.selected {
        ui.add_space(8.0);
        let open_day = show_day_card(ui, sel, &imported);
        if open_day {
            app.config.current_view = ViewMode::Day;
        }
    }
}

// ── Cell action ───────────────────────────────────────────────────────────────

enum CellAction {
    None,
    Select,
    OpenDay,
}

fn draw_cell(
    ui: &mut Ui,
    d: NaiveDate,
    lunar: &LunarInfo,
    in_month: bool,
    is_today: bool,
    is_weekend: bool,
    is_selected: bool,
    holiday: Option<HolidayKind>,
    has_memo: bool,
) -> CellAction {
    let visuals = ui.style().visuals.clone();
    let (rect, response) = ui.allocate_exact_size(CELL_SIZE, Sense::click());

    // Determine background color based on selection, hover, today, or holiday/workday status
    let bg_color = if is_selected {
        if is_today {
            Some(BLUE.gamma_multiply(0.15))
        } else {
            Some(visuals.selection.bg_fill.gamma_multiply(0.25))
        }
    } else if response.hovered() {
        Some(visuals.widgets.hovered.bg_fill.gamma_multiply(0.15))
    } else if in_month {
        match holiday {
            Some(HolidayKind::Holiday) => Some(Color32::from_rgba_unmultiplied(220, 55, 50, 10)),
            Some(HolidayKind::Workday) => Some(Color32::from_rgba_unmultiplied(140, 140, 150, 12)),
            None => None,
        }
    } else {
        // Not in current month: give it a distinct dimmed background
        Some(visuals.faint_bg_color)
    };

    if let Some(bg) = bg_color {
        ui.painter().rect_filled(
            rect.shrink(1.0),
            Rounding::same(theme::CELL_ROUNDING),
            bg,
        );
    }

    // Today: blue rounded-rect stroke.
    if is_today {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            Rounding::same(theme::CELL_ROUNDING),
            Stroke::new(2.0_f32, BLUE),
        );
    }

    // Day digit.
    let (digit_color, digit_fs) = if !in_month {
        let base_color = if is_weekend { OVERFLOW_RED } else { visuals.weak_text_color() };
        (base_color.gamma_multiply(0.4), DIGIT_OFS)
    } else if is_today {
        (BLUE, DIGIT_FS)
    } else if is_weekend {
        (RED, DIGIT_FS)
    } else {
        (visuals.text_color(), DIGIT_FS)
    };
    ui.painter().text(
        pos2(rect.min.x + LEFT, rect.min.y + DIGIT_Y),
        Align2::LEFT_TOP,
        d.day().to_string(),
        FontId::proportional(digit_fs),
        digit_color,
    );

    // 「今」badge for today; 「休」/「班」badge for holiday/workday (right-top corner).
    // Priority: today's 「今」 badge wins; then holiday/workday badge.
    // The badge for holiday/workday is ONLY shown on current-month cells.
    if is_today {
        ui.painter().text(
            pos2(rect.max.x - 6.0, rect.min.y + 3.0),
            Align2::RIGHT_TOP,
            "今",
            FontId::proportional(BADGE_FS),
            BLUE,
        );
    } else if in_month {
        match holiday {
            Some(HolidayKind::Holiday) => {
                draw_badge(ui, rect, "休", HOLIDAY_RED);
            }
            Some(HolidayKind::Workday) => {
                draw_badge(ui, rect, "班", WORKDAY_AMBER);
            }
            None => {}
        }
    }

    // Lunar subtitle.
    let sub_text = if lunar.lunar_day == 1 {
        format!("{}月", lunar.lunar_month)
    } else if let Some(ref term) = lunar.solar_term {
        term.clone()
    } else {
        lunar_day_cn(lunar.lunar_day)
    };
    let is_special = lunar.solar_term.is_some() || lunar.lunar_day == 1;
    let sub_color = if !in_month {
        visuals.weak_text_color().gamma_multiply(0.4)
    } else if is_special {
        theme::ACCENT_SOLAR_TERM
    } else if is_weekend {
        RED.gamma_multiply(0.8)
    } else {
        visuals.weak_text_color()
    };
    ui.painter().text(
        pos2(rect.min.x + LEFT, rect.min.y + SUB_Y),
        Align2::LEFT_TOP,
        &sub_text,
        FontId::proportional(SUB_FS),
        sub_color,
    );

    if has_memo {
        let line_y = rect.max.y - 4.0;
        let line_x_start = rect.min.x + 8.0;
        let line_x_end = rect.max.x - 8.0;
        let stroke_color = if in_month {
            RED
        } else {
            RED.gamma_multiply(0.3)
        };
        ui.painter().line_segment(
            [pos2(line_x_start, line_y), pos2(line_x_end, line_y)],
            Stroke::new(2.0_f32, stroke_color),
        );
    }

    // Interaction: double-click → open day view; single click → select.
    if response.double_clicked() {
        CellAction::OpenDay
    } else if response.clicked() {
        CellAction::Select
    } else {
        CellAction::None
    }
}

// ── Info card ─────────────────────────────────────────────────────────────────

/// Renders the selected-day card below the grid.
/// Returns `true` if the user wants to open the day view.
fn show_day_card(ui: &mut Ui, sel: NaiveDate, imported: &[ImportedEvent]) -> bool {
    let lunar = lunar_for_date(sel);

    // ── Parse 宜/忌 from almanac events on this day ───────────────────────
    let day_events: Vec<&ImportedEvent> =
        imported.iter().filter(|e| e.start_date == sel).collect();

    let (yi, ji) = parse_yi_ji(&day_events);

    // ── Festival countdown ─────────────────────────────────────────────────
    let countdown = next_festival(sel);

    // ── Card frame ────────────────────────────────────────────────────────
    let visuals = ui.style().visuals.clone();
    let card_fill = if visuals.dark_mode {
        Color32::from_rgb(34, 36, 44)
    } else {
        Color32::from_rgb(250, 250, 252)
    };
    let border_color = if visuals.dark_mode {
        Color32::from_rgb(50, 52, 62)
    } else {
        Color32::from_rgb(230, 230, 235)
    };

    let mut open_day = false;

    // Constrain the card to match the calendar grid width (7 columns).
    let grid_width = CELL_W * 7.0;
    let available = ui.available_width();
    let card_width = grid_width.min(available);

    Frame::none()
        .fill(card_fill)
        .stroke(Stroke::new(1.0_f32, border_color))
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::symmetric(16.0, 14.0))
        .show(ui, |ui| {
            ui.set_min_width(card_width - 32.0); // subtract inner_margin × 2
            ui.set_max_width(card_width - 32.0);
            
            // Top row: [left info] [right 宜/忌] [arrow]
            ui.horizontal(|ui| {
                // Left side: Lunar and Ganzhi info with a vertical accent bar
                ui.horizontal(|ui| {
                    // Styled vertical accent bar
                    let accent_rect = ui.allocate_exact_size(Vec2::new(3.0, 36.0), Sense::hover()).0;
                    ui.painter().rect_filled(accent_rect, Rounding::same(1.5), BLUE);
                    ui.add_space(8.0);
                    
                    ui.vertical(|ui| {
                        let lunar_title = format!(
                            "{}{}月{}",
                            if lunar.is_leap_month { "闰" } else { "" },
                            month_cn(lunar.lunar_month),
                            day_cn_full(lunar.lunar_day),
                        );
                        ui.label(
                            egui::RichText::new(&lunar_title)
                                .size(17.0)
                                .strong()
                                .color(visuals.text_color()),
                        );
                        let zodiac = ganzhi_zodiac(&lunar.ganzhi_year);
                        ui.label(
                            egui::RichText::new(format!("{}年 · 属{}", lunar.ganzhi_year, zodiac))
                                .size(12.0)
                                .color(visuals.weak_text_color()),
                        );
                    });
                });

                ui.add_space(20.0);

                // Right side: 宜 / 忌 block
                ui.vertical(|ui| {
                    if !yi.is_empty() {
                        ui.horizontal(|ui| {
                            yi_ji_badge(ui, "宜", Color32::from_rgb(225, 60, 60));
                            ui.add_space(6.0);
                            let text = truncate_str(&yi.join(" · "), 32);
                            ui.label(
                                egui::RichText::new(text)
                                    .size(12.0)
                                    .color(visuals.text_color()),
                            );
                        });
                    }
                    if !ji.is_empty() {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            yi_ji_badge(ui, "忌", Color32::from_rgb(70, 70, 80));
                            ui.add_space(6.0);
                            let text = truncate_str(&ji.join(" · "), 32);
                            ui.label(
                                egui::RichText::new(text)
                                    .size(12.0)
                                    .color(visuals.text_color()),
                            );
                        });
                    }
                    if yi.is_empty() && ji.is_empty() {
                        ui.label(
                            egui::RichText::new("暂无老黄历数据")
                                .size(12.0)
                                .color(visuals.weak_text_color()),
                        );
                    }
                });

                // Arrow button (right-align via filling remaining space)
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let arrow_btn = ui.add(egui::Label::new(
                        egui::RichText::new("›")
                            .size(24.0)
                            .strong()
                            .color(BLUE),
                    ).sense(Sense::click()));
                    if arrow_btn.clicked() {
                        open_day = true;
                    }
                });
            });

            // Separator + countdown pill
            if let Some((name, days)) = countdown {
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);
                
                // Render countdown inside a pill shape
                let pill_bg = if visuals.dark_mode {
                    Color32::from_rgb(46, 48, 58)
                } else {
                    Color32::from_rgb(240, 244, 252)
                };
                
                Frame::none()
                    .fill(pill_bg)
                    .rounding(Rounding::same(8.0))
                    .inner_margin(Margin::symmetric(10.0, 6.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("📅")
                                    .size(12.0),
                            );
                            ui.add_space(4.0);
                            let msg = if days == 0 {
                                format!("今天是 {}", name)
                            } else {
                                format!("距离 {} 还有 {} 天", name, days)
                            };
                            ui.label(
                                egui::RichText::new(msg)
                                    .size(11.5)
                                    .color(BLUE)
                                    .strong(),
                            );
                        });
                    });
            }
        });

    open_day
}

/// Draw a small colored badge with a single character (宜 or 忌).
fn yi_ji_badge(ui: &mut Ui, ch: &str, color: Color32) {
    let size = Vec2::splat(16.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(3.0), color);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        ch,
        FontId::proportional(10.0),
        Color32::WHITE,
    );
}

// ── Data helpers ──────────────────────────────────────────────────────────────

/// Parse 宜/忌 activity lists from the day's imported events.
/// Tries several common almanac ICS formats:
///   - summary = "宜" or "忌", description = activity list
///   - summary contains "宜：..." or "忌：..."
///   - description contains "宜：..." and "忌：..."
fn parse_yi_ji(events: &[&ImportedEvent]) -> (Vec<String>, Vec<String>) {
    let mut yi: Vec<String> = Vec::new();
    let mut ji: Vec<String> = Vec::new();

    for ev in events {
        // The almanac DESCRIPTION uses the ICS text escape `\n` (literal
        // backslash + 'n', NOT a real newline) as a line separator, e.g.:
        //   "📅 公历：2026-07-10\n✅ 宜：祈福　订盟\n❌ 忌：出行"
        // Activities within a section are separated by ideographic space U+3000 (　).
        let segments: Vec<&str> = ev.description.split("\\n").collect();
        for seg in &segments {
            let seg = seg.trim();
            if let Some(rest) = seg
                .strip_prefix("✅ 宜：")
                .or_else(|| seg.strip_prefix("宜："))
                .or_else(|| seg.strip_prefix("宜:"))
            {
                yi.extend(split_ideographic(rest));
            } else if let Some(rest) = seg
                .strip_prefix("❌ 忌：")
                .or_else(|| seg.strip_prefix("忌："))
                .or_else(|| seg.strip_prefix("忌:"))
            {
                ji.extend(split_ideographic(rest));
            }
        }
    }

    yi.dedup();
    ji.dedup();
    (yi, ji)
}

/// Split on ideographic space U+3000 (　), the separator used by the almanac feed.
/// Falls back to ASCII spaces / commas when no ideographic space is present.
fn split_ideographic(s: &str) -> Vec<String> {
    if s.contains('\u{3000}') {
        s.split('\u{3000}')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect()
    } else {
        s.split(['、', '，', ',', ' '])
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect()
    }
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else {
        chars[..max_chars].iter().collect::<String>() + "..."
    }
}

// ── Festival countdown ────────────────────────────────────────────────────────

/// Returns (festival_name, days_until) for the next upcoming festival
/// from `from`. Returns `None` if nothing is found within 366 days.
fn next_festival(from: NaiveDate) -> Option<(String, i64)> {
    // Fixed solar festivals (year-independent).
    let solar: &[(u32, u32, &str)] = &[
        (1, 1, "元旦"),
        (2, 14, "情人节"),
        (3, 8, "妇女节"),
        (5, 1, "劳动节"),
        (6, 1, "儿童节"),
        (10, 1, "国庆节"),
        (12, 25, "圣诞节"),
    ];

    // Lunar festivals (month, day within lunar calendar, name).
    let lunar_fests: &[(u32, u32, &str)] = &[
        (1, 1, "春节"),
        (1, 15, "元宵节"),
        (5, 5, "端午节"),
        (7, 7, "七夕节"),
        (7, 15, "中元节"),
        (8, 15, "中秋节"),
        (9, 9, "重阳节"),
        (12, 30, "除夕"),
    ];

    let mut best: Option<(String, i64)> = None;

    // Check solar festivals for current year and next year.
    for &(m, d, name) in solar {
        for year_offset in 0i32..=1 {
            let y = from.year() + year_offset;
            if let Some(fdate) = NaiveDate::from_ymd_opt(y, m, d) {
                let diff = fdate.signed_duration_since(from).num_days();
                if diff >= 0 {
                    if best.as_ref().map(|(_, bd)| diff < *bd).unwrap_or(true) {
                        best = Some((name.to_string(), diff));
                    }
                    break;
                }
            }
        }
    }

    // Check lunar festivals.
    for &(lm, ld, name) in lunar_fests {
        // Try current lunar year and next.
        for year_offset in 0i32..=1 {
            let ly = lunardate::LunarDate::from_naive_date(&from)
                .map(|l| l.year() + year_offset)
                .unwrap_or(from.year() + year_offset);
            // LunarDate::new() returns Self directly (no Result).
            // Convert to Gregorian via to_solar_date().
            let ldate = lunardate::LunarDate::new(ly, lm, ld, false);
            if let Ok(gdate) = ldate.to_solar_date() {
                let diff = gdate.signed_duration_since(from).num_days();
                if diff >= 0 {
                    if best.as_ref().map(|(_, bd)| diff < *bd).unwrap_or(true) {
                        best = Some((name.to_string(), diff));
                    }
                    break;
                }
            }
        }
    }

    best
}

// ── Lunar text helpers ────────────────────────────────────────────────────────

fn lunar_day_cn(day: u32) -> String {
    day_cn_full(day)
}

/// Full Chinese ordinal for lunar day (初一…三十).
fn day_cn_full(day: u32) -> String {
    const U: [&str; 11] = ["", "一", "二", "三", "四", "五", "六", "七", "八", "九", "十"];
    match day {
        1 => "初一".into(),
        2..=9 => format!("初{}", U[day as usize]),
        10 => "初十".into(),
        11..=19 => format!("十{}", U[(day - 10) as usize]),
        20 => "二十".into(),
        21..=29 => format!("廿{}", U[(day - 20) as usize]),
        30 => "三十".into(),
        _ => format!("{}日", day),
    }
}

/// Chinese month name (正月…腊月).
fn month_cn(m: u32) -> &'static str {
    match m {
        1 => "正",
        2 => "二",
        3 => "三",
        4 => "四",
        5 => "五",
        6 => "六",
        7 => "七",
        8 => "八",
        9 => "九",
        10 => "十",
        11 => "冬",
        12 => "腊",
        _ => "?",
    }
}

/// Extract the zodiac animal from the earthly branch of a ganzhi string (2 chars).
fn ganzhi_zodiac(gz: &str) -> &'static str {
    let branch = gz.chars().nth(1).unwrap_or('?');
    match branch {
        '子' => "鼠",
        '丑' => "牛",
        '寅' => "虎",
        '卯' => "兔",
        '辰' => "龙",
        '巳' => "蛇",
        '午' => "马",
        '未' => "羊",
        '申' => "猴",
        '酉' => "鸡",
        '戌' => "狗",
        '亥' => "猪",
        _ => "?",
    }
}

#[allow(dead_code)]
/// Classify an imported event from the 法定节假日与补班 subscription.
/// Returns `None` for events from other subscriptions (almanac, etc.).
fn classify_holiday_event(ev: &ImportedEvent) -> Option<HolidayKind> {
    let s = &ev.summary;
    // The bboy.app holiday feed uses 🎉 for holidays and 🔧 for workdays.
    if s.starts_with("🎉") || ev.description.starts_with("法定节假日") {
        Some(HolidayKind::Holiday)
    } else if s.starts_with("🔧") || ev.description.starts_with("调休补班") {
        Some(HolidayKind::Workday)
    } else {
        None
    }
}

/// Draw a small rounded-rect badge with a single Chinese character in the
/// top-right corner of `cell_rect`.
fn draw_badge(ui: &mut Ui, cell_rect: Rect, label: &str, color: Color32) {
    let size = Vec2::new(14.0, 14.0);
    let badge_rect = Rect::from_min_size(
        pos2(cell_rect.max.x - size.x - 2.0, cell_rect.min.y + 2.0),
        size,
    );
    ui.painter()
        .rect_filled(badge_rect, Rounding::same(3.0), color);
    ui.painter().text(
        badge_rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(9.0),
        Color32::WHITE,
    );
}

#[allow(dead_code)]
fn _unused(_r: Response) {}

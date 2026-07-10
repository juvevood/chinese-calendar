//! Visual extras layered on top of egui's built-in dark/light palette.
//!
//! egui 0.29 already drives dark/light switching via
//! [`egui::Context::set_theme`]; we forward the user's choice (or
//! `ThemePreference::System` on first launch) and let egui handle the
//! widget-level colors. This module only adds the *calendar-specific*
//! accent colors — solar-term red, weekend tint, today marker — picked to
//! read on both themes so the calendar stays legible in light or dark.

use egui::Color32;

/// Solar term & lunar 1st-of-month accent. Coral red — readable on both
/// pale and dark backgrounds. Used for the lunar subtitle text.
pub const ACCENT_SOLAR_TERM: Color32 = Color32::from_rgb(199, 80, 65);

/// Local memo chip text color. Warm orange that contrasts against both
/// light and dark cell backgrounds.
pub const ACCENT_MEMO_LOCAL: Color32 = Color32::from_rgb(212, 130, 38);

/// Imported / ICS-subscription event chip text color. Cool blue.
pub const ACCENT_MEMO_IMPORTED: Color32 = Color32::from_rgb(60, 110, 200);

/// Tint applied to weekend digits (Sat / Sun). Neutral gray that's
/// visible on both themes but recedes so it doesn't fight the rest.
pub const WEEKEND_TINT: Color32 = Color32::from_rgb(135, 135, 145);

/// Stroke color for "today" cell. Same coral-red family as solar terms
/// so the user can quickly locate the current date.
pub const TODAY_BORDER: Color32 = Color32::from_rgb(229, 90, 60);

/// Round-corner radius for month-view cells.
pub const CELL_ROUNDING: f32 = 8.0;

/// Round-corner radius for the event-dialog window and settings panel
/// sections.
pub const PANEL_ROUNDING: f32 = 6.0;

/// Apply project-wide style tweaks that don't depend on mode.
///
/// Currently a no-op seam — egui's defaults already give us nice padding
/// and rounded menu bars — but the function exists so the call sites
/// stay stable while we iterate. Adding e.g. uniform spacing would go
/// here.
pub fn apply(_ctx: &egui::Context) {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sanity: ensure the named colors are distinct (sanity guard so a
    /// future refactor doesn't accidentally merge two roles).
    #[test]
    fn accents_are_distinct() {
        let palette = [
            ACCENT_SOLAR_TERM,
            ACCENT_MEMO_LOCAL,
            ACCENT_MEMO_IMPORTED,
            WEEKEND_TINT,
            TODAY_BORDER,
        ];
        for i in 0..palette.len() {
            for j in (i + 1)..palette.len() {
                assert_ne!(palette[i], palette[j], "duplicate color at {i}/{j}");
            }
        }
    }
}

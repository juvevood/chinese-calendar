//! Locate and register a CJK-capable font so Chinese characters render.
//!
//! egui / eframe does **not** read fontconfig or `/usr/share/fonts`
//! automatically — `ctx.set_fonts(...)` must be called explicitly with a
//! `FontDefinitions` table. Without that, every CJK glyph is tofu.
//!
//! We probe a list of well-known font paths (NixOS pinned-store paths first
//! for the maintainer's dev box, then FHS dist paths, then macOS / Windows)
//! and install the first match as the primary proportional-font fallback.
//! Face index 0 is used; for `NotoSansCJK-VF.otf.ttc` (variable font) and
//! similar all-script collections that's the right choice.

use std::path::PathBuf;

/// Font files to try, in priority order. The first readable file wins.
const CANDIDATE_PATHS: &[&str] = &[
    // NixOS — pinned store paths. These will go stale if the user
    // `nix-collect-garbage`s and rebuilds without re-pinning; we just
    // skip and fall through to the FHS paths.
    "/nix/store/02m1nildcklbx1zpiaxy0cncp202r1d9-noto-fonts-cjk-sans-2.004/share/fonts/opentype/noto-cjk/NotoSansCJK-VF.otf.ttc",
    "/nix/store/718cfmjg32yvbr42q6bbdysiq5zsi400-sarasa-gothic-1.0.40/share/fonts/truetype/Sarasa-Regular.ttc",
    // FHS Linux (Debian/Ubuntu/Fedora/Arch).
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    // macOS — PingFang ships Simplified Chinese.
    "/System/Library/Fonts/PingFang.ttc",
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
    "/System/Library/Fonts/STHeiti Medium.ttc",
    // Windows — Microsoft YaHei.
    "C:/Windows/Fonts/msyh.ttc",
];

/// Find a usable CJK font on disk and return its raw bytes, or `None` if
/// no candidate exists.
pub fn load_cjk_font_bytes() -> Option<Vec<u8>> {
    for path in CANDIDATE_PATHS {
        let p = PathBuf::from(path);
        if !p.is_file() {
            continue;
        }
        match std::fs::read(&p) {
            Ok(bytes) => {
                log::info!("loaded CJK font from {}", p.display());
                return Some(bytes);
            }
            Err(e) => {
                log::warn!("could not read CJK font {}: {}", p.display(), e);
            }
        }
    }
    log::warn!("no CJK font found — Chinese characters will render as tofu");
    None
}

/// Install a CJK-capable font into the given egui context as the
/// highest-priority Proportional fallback (and as a Monospace fallback).
/// Silently no-ops if no font file is found; the binary still runs.
pub fn install_into(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    if let Some(bytes) = load_cjk_font_bytes() {
        fonts
            .font_data
            .insert("cjk".into(), egui::FontData::from_owned(bytes));
        fonts
            .families
            .get_mut(&egui::FontFamily::Proportional)
            .unwrap()
            .insert(0, "cjk".into());
        fonts
            .families
            .get_mut(&egui::FontFamily::Monospace)
            .unwrap()
            .push("cjk".into());
    }
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On the maintainer's NixOS dev box this should always succeed; on a
    /// bare CI runner it may not — we just assert no panic.
    #[test]
    fn load_cjk_font_does_not_panic() {
        let _ = load_cjk_font_bytes();
    }
}

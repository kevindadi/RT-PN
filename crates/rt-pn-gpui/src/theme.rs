//! Shared precision-dark visual design tokens for RT-PN GPUI.

use gpui_kit::{Hsla, Rgba, rgb, rgba};
use rt_pn_core::triage::{LineSeverity, ReviewMark, TriageCategory};

// Surfaces
pub fn bg_canvas() -> Rgba {
    rgb(0x0b1017)
}

pub fn bg_panel() -> Rgba {
    rgb(0x111822)
}

pub fn bg_elevated() -> Rgba {
    rgb(0x172130)
}

pub fn bg_hover() -> Rgba {
    rgb(0x1d2a3d)
}

pub fn bg_selected() -> Rgba {
    rgb(0x16324a)
}

// Borders
pub fn border_subtle() -> Rgba {
    rgb(0x1e2c3e)
}

pub fn border_strong() -> Rgba {
    rgb(0x2d425c)
}

// Text
pub fn text_primary() -> Rgba {
    rgb(0xe6eef8)
}

pub fn text_secondary() -> Rgba {
    rgb(0x9cb1c9)
}

pub fn text_muted() -> Rgba {
    rgb(0x637a94)
}

// Semantic accents
pub fn accent_cyan() -> Rgba {
    rgb(0x38bdf8)
}

pub fn accent_teal() -> Rgba {
    rgb(0x2dd4bf)
}

pub fn accent_green() -> Rgba {
    rgb(0x22c55e)
}

pub fn accent_amber() -> Rgba {
    rgb(0xf59e0b)
}

pub fn accent_red() -> Rgba {
    rgb(0xf43f5e)
}

pub fn accent_violet() -> Rgba {
    rgb(0xa78bfa)
}

pub fn accent_blue() -> Rgba {
    rgb(0x60a5fa)
}

pub fn tint_cyan() -> Rgba {
    rgba(0x38bdf824)
}

pub fn tint_green() -> Rgba {
    rgba(0x22c55e24)
}

pub fn tint_amber() -> Rgba {
    rgba(0xf59e0b26)
}

pub fn tint_red() -> Rgba {
    rgba(0xf43f5e2c)
}

pub fn category_color(cat: TriageCategory) -> Rgba {
    match cat {
        TriageCategory::HeaderOverview => accent_blue(),
        TriageCategory::WcetTiming => accent_teal(),
        TriageCategory::Function => accent_cyan(),
        TriageCategory::Block => accent_violet(),
        TriageCategory::Instruction => text_muted(),
        TriageCategory::CallEdge => rgb(0x818cf8),
        TriageCategory::ConcurrencyLock => rgb(0xf472b6),
        TriageCategory::Diagnostic => accent_amber(),
        TriageCategory::AlertViolation => accent_red(),
        TriageCategory::Other => text_secondary(),
    }
}

pub fn severity_color(sev: LineSeverity) -> Rgba {
    match sev {
        LineSeverity::Info => text_muted(),
        LineSeverity::Ok => accent_green(),
        LineSeverity::Warn => accent_amber(),
        LineSeverity::Error => accent_red(),
    }
}

pub fn mark_color(mark: ReviewMark) -> Rgba {
    match mark {
        ReviewMark::Reviewed => accent_green(),
        ReviewMark::Flagged => accent_red(),
        ReviewMark::Bookmarked => accent_amber(),
    }
}

pub fn core_color(core: i64) -> Hsla {
    let palette = [
        rgb(0x38bdf8),
        rgb(0x2dd4bf),
        rgb(0xa78bfa),
        rgb(0xf472b6),
        rgb(0xfbbf24),
        rgb(0x4ade80),
        rgb(0xfb7185),
        rgb(0x60a5fa),
    ];
    if core < 0 {
        rgb(0x64748b).into()
    } else {
        palette[(core as usize) % palette.len()].into()
    }
}

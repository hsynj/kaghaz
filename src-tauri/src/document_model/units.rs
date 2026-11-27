//! Twips, points, half-points, and CSS pixel conversion utilities.

pub const TWIPS_PER_INCH: u32 = 1440;
pub const TWIPS_PER_PT: f32 = 20.0;
pub const TWIPS_PER_CSS_PX: f32 = 15.0;

pub const A4_WIDTH_TWIPS: u32 = 11906;
pub const A4_HEIGHT_TWIPS: u32 = 16838;

pub const LETTER_WIDTH_TWIPS: u32 = 12240;
pub const LETTER_HEIGHT_TWIPS: u32 = 15840;

pub const LEGAL_WIDTH_TWIPS: u32 = 12240;
pub const LEGAL_HEIGHT_TWIPS: u32 = 20160;

/// Converts twips (`1/20 pt`) to points (`pt`).
pub fn twips_to_pt(twips: i32) -> f32 {
    twips as f32 / TWIPS_PER_PT
}

/// Converts points (`pt`) to nearest integer twips (`1/20 pt`).
pub fn pt_to_twips(pt: f32) -> i32 {
    (pt * TWIPS_PER_PT).round() as i32
}

/// Converts OOXML half-points (`w:sz`, `w:szCs`) to points (`pt`).
pub fn half_points_to_pt(half_points: u32) -> f32 {
    half_points as f32 / 2.0
}

/// Converts points (`pt`) to nearest OOXML half-points (`w:sz`, `w:szCs`).
pub fn pt_to_half_points(pt: f32) -> u32 {
    if pt <= 0.0 || !pt.is_finite() {
        return 0;
    }
    (pt * 2.0).round() as u32
}

/// Converts twips to CSS pixels at 96 DPI (`1 px = 15 twips`).
pub fn twips_to_px(twips: u32) -> f32 {
    twips as f32 / TWIPS_PER_CSS_PX
}

/// Converts CSS pixels at 96 DPI to nearest unsigned twips.
pub fn px_to_twips(px: f32) -> u32 {
    if px <= 0.0 || !px.is_finite() {
        return 0;
    }
    (px * TWIPS_PER_CSS_PX).round() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_twips_and_points_roundtrip() {
        assert_eq!(twips_to_pt(240), 12.0);
        assert_eq!(twips_to_pt(-180), -9.0);
        assert_eq!(pt_to_twips(12.0), 240);
        assert_eq!(pt_to_twips(8.5), 170);
    }

    #[test]
    fn converts_half_points_and_points() {
        assert_eq!(half_points_to_pt(24), 12.0);
        assert_eq!(half_points_to_pt(29), 14.5);
        assert_eq!(pt_to_half_points(12.0), 24);
        assert_eq!(pt_to_half_points(14.5), 29);
    }

    #[test]
    fn converts_twips_and_css_px_at_96_dpi() {
        assert_eq!(twips_to_px(1440), 96.0);
        assert_eq!(px_to_twips(96.0), 1440);
    }
}

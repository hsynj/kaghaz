//! Document sections, paper presets, orientation, and page margins.

use serde::{Deserialize, Serialize};

use super::block::BlockNode;
use super::inline::TextDirection;
use super::units::{
    A4_HEIGHT_TWIPS, A4_WIDTH_TWIPS, LEGAL_HEIGHT_TWIPS, LEGAL_WIDTH_TWIPS, LETTER_HEIGHT_TWIPS,
    LETTER_WIDTH_TWIPS,
};

/// Standard paper size presets supported by Kaghaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PageSizePreset {
    #[default]
    A4,
    Letter,
    Legal,
    Custom,
}

/// Physical page orientation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PageOrientation {
    #[default]
    Portrait,
    Landscape,
}

/// Section page margins in twips (`1440 twips = 1 inch`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageMargins {
    pub top_twips: u32,
    pub right_twips: u32,
    pub bottom_twips: u32,
    pub left_twips: u32,
    pub header_twips: u32,
    pub footer_twips: u32,
}

impl Default for PageMargins {
    fn default() -> Self {
        Self {
            top_twips: 1440,
            right_twips: 1440,
            bottom_twips: 1440,
            left_twips: 1440,
            header_twips: 720,
            footer_twips: 720,
        }
    }
}

/// Page number numeral system used in page footers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PageNumberFormat {
    #[default]
    Decimal,
    Persian,
}

/// Section page geometry and section-level base directionality.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSetup {
    pub preset: PageSizePreset,
    pub orientation: PageOrientation,
    pub width_twips: u32,
    pub height_twips: u32,
    pub margins: PageMargins,
    pub default_direction: TextDirection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_page_numbers: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_number_format: Option<PageNumberFormat>,
}

impl PageSetup {
    /// Constructs a `PageSetup` for a given paper preset, orientation, and default direction.
    pub fn from_preset(
        preset: PageSizePreset,
        orientation: PageOrientation,
        default_direction: TextDirection,
    ) -> Self {
        let (base_w, base_h) = match preset {
            PageSizePreset::A4 | PageSizePreset::Custom => (A4_WIDTH_TWIPS, A4_HEIGHT_TWIPS),
            PageSizePreset::Letter => (LETTER_WIDTH_TWIPS, LETTER_HEIGHT_TWIPS),
            PageSizePreset::Legal => (LEGAL_WIDTH_TWIPS, LEGAL_HEIGHT_TWIPS),
        };

        let (width_twips, height_twips) = match orientation {
            PageOrientation::Portrait => (base_w, base_h),
            PageOrientation::Landscape => (base_h, base_w),
        };

        Self {
            preset,
            orientation,
            width_twips,
            height_twips,
            margins: PageMargins::default(),
            default_direction,
            header_text: None,
            footer_text: None,
            show_page_numbers: None,
            page_number_format: None,
        }
    }
}

impl Default for PageSetup {
    fn default() -> Self {
        // Default: A4 Portrait (210mm x 297mm = 11906 x 16838 twips)
        Self::from_preset(
            PageSizePreset::A4,
            PageOrientation::Portrait,
            TextDirection::Auto,
        )
    }
}

/// A paginated document section sharing one `PageSetup`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub id: String,
    pub page_setup: PageSetup,
    pub blocks: Vec<BlockNode>,
}

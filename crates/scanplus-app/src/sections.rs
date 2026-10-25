//! Interface-only enums that have no Python `core` counterpart: the collapsible settings
//! sections and the crop-size choices (`main_window.py`'s `Part` and `CropSize`). Plain Rust,
//! no Slint, so it is tested without a window.

/// The collapsible parts of the settings column; the opened ones are remembered by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// The Filter section.
    Filter,
    /// The Crop section.
    Crop,
    /// The Color section.
    Color,
}

impl Part {
    /// Every part, in the order the column shows them.
    pub const ALL: [Self; 3] = [Self::Filter, Self::Crop, Self::Color];

    /// The title shown on the section's header.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Filter => "Filter",
            Self::Crop => "Crop",
            Self::Color => "Color",
        }
    }

    /// The name stored in `Setting::OpenSections` (ScanIt stored the enum member's name).
    #[must_use]
    pub fn stored_name(self) -> &'static str {
        match self {
            Self::Filter => "FILTER",
            Self::Crop => "CROP",
            Self::Color => "COLOR",
        }
    }

    /// The part a stored name refers to; older ScanIt versions stored the title instead
    /// (`"Filter"`), so both spellings are understood.
    #[must_use]
    pub fn parse(stored: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|part| part.stored_name().eq_ignore_ascii_case(stored))
    }
}

/// The Crop section's "Crop size" choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CropSize {
    /// The whole scanner bed.
    WholeBed,
    /// Whatever the person dragged.
    Manual,
    /// Found automatically ("Find originals now").
    Auto,
    /// 210 x 297 mm.
    A4,
    /// 148 x 210 mm.
    A5,
    /// 8.5 x 11 in.
    Letter,
    /// 10 x 15 cm.
    Photo10x15,
    /// 13 x 18 cm.
    Photo13x18,
}

impl CropSize {
    /// Every choice, in the order the drop-down shows them.
    pub const ALL: [Self; 8] = [
        Self::WholeBed,
        Self::Manual,
        Self::Auto,
        Self::A4,
        Self::A5,
        Self::Letter,
        Self::Photo10x15,
        Self::Photo13x18,
    ];

    /// The text shown in the drop-down.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::WholeBed => "Whole bed",
            Self::Manual => "Manual",
            Self::Auto => "Auto (find originals)",
            Self::A4 => "A4 (210 x 297 mm)",
            Self::A5 => "A5 (148 x 210 mm)",
            Self::Letter => "Letter (8.5 x 11 in)",
            Self::Photo10x15 => "Photo 10 x 15 cm",
            Self::Photo13x18 => "Photo 13 x 18 cm",
        }
    }

    /// The fixed size in mm, for the sizes that have one.
    #[must_use]
    pub fn size_mm(self) -> Option<(f64, f64)> {
        match self {
            Self::A4 => Some((210.0, 297.0)),
            Self::A5 => Some((148.0, 210.0)),
            Self::Letter => Some((215.9, 279.4)),
            Self::Photo10x15 => Some((102.0, 152.0)),
            Self::Photo13x18 => Some((127.0, 178.0)),
            Self::WholeBed | Self::Manual | Self::Auto => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_round_trips_through_its_stored_name() {
        for part in Part::ALL {
            assert_eq!(Part::parse(part.stored_name()), Some(part));
        }
        assert_eq!(Part::parse("bogus"), None);
    }

    #[test]
    fn the_fixed_sizes_match_scanit() {
        assert_eq!(CropSize::A4.size_mm(), Some((210.0, 297.0)));
        assert_eq!(CropSize::WholeBed.size_mm(), None);
    }
}

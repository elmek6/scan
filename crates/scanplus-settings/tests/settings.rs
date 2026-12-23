//! Regression tests for Python-compatible setting names and value parsing.

use scanplus_settings::{
    AdjustSetting, PrintSetting, Setting, SettingKey, SettingValue, get_enum, get_flag, get_float,
    get_int,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rotation {
    None,
    Half,
}

impl SettingValue for Rotation {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "NONE" => Some(Self::None),
            "HALF" => Some(Self::Half),
            _ => None,
        }
    }
}

#[test]
fn test_key_names_and_old_values() {
    assert_eq!(
        Setting::PreviewResolution.stored_name(),
        "previewResolution"
    );
    assert_eq!(AdjustSetting::BlackClip.stored_name(), "adjust/black_clip");
    assert_eq!(PrintSetting::AutoCenter.stored_name(), "print/auto_center");

    assert_eq!(get_enum(Some("HALF"), Rotation::None), Rotation::Half);
    assert_eq!(get_enum(Some("unknown"), Rotation::None), Rotation::None);
    assert_eq!(get_float(Some("nonsense"), 1.0), 1.0);
    assert_eq!(get_int(Some("nonsense"), 7), 7);
}

#[test]
fn test_all_key_names() {
    let expected_settings = [
        "geometry",
        "splitter3",
        "device",
        "source",
        "mode",
        "previewResolution",
        "scanResolution",
        "fullScan",
        "rememberResolution",
        "openSections",
        "folder",
        "jpegQuality",
        "tiffCompression",
        "saveChoice",
        "rulerPercent",
    ];
    let expected_adjustments = [
        "adjust/auto_levels",
        "adjust/black_clip",
        "adjust/white_clip",
        "adjust/balance",
        "adjust/brightness",
        "adjust/contrast",
        "adjust/gamma",
        "adjust/descreen",
        "adjust/sharpen",
        "adjust/threshold",
        "adjust/rotation",
        "adjust/mirror",
        "adjust/invert",
    ];
    let expected_print = [
        "print/printer",
        "print/arrange",
        "print/rotate",
        "print/resolution",
        "print/what",
        "print/page_scaling",
        "print/reverse",
        "print/collate",
        "print/auto_rotate",
        "print/auto_center",
        "print/position_x",
        "print/position_y",
        "print/subset",
    ];

    assert_eq!(
        Setting::ALL
            .iter()
            .map(|key| key.stored_name())
            .collect::<Vec<_>>(),
        expected_settings
    );
    assert_eq!(
        AdjustSetting::ALL
            .iter()
            .map(|key| key.stored_name())
            .collect::<Vec<_>>(),
        expected_adjustments
    );
    assert_eq!(
        PrintSetting::ALL
            .iter()
            .map(|key| key.stored_name())
            .collect::<Vec<_>>(),
        expected_print
    );
}

#[test]
fn test_old_flag_and_number_values() {
    assert!(get_flag(Some("true"), false));
    assert!(get_flag(Some("TRUE"), false));
    assert!(get_flag(Some("1"), false));
    assert!(!get_flag(Some("yes"), true));
    assert!(!get_flag(Some(" true "), true));
    assert!(get_flag(None, true));
    assert_eq!(get_int(Some(" -12 "), 0), -12);
    assert_eq!(get_float(Some("1.5"), 0.0), 1.5);
}

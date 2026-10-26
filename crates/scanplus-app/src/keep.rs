//! The corrections and the colour mode the window keeps between runs (ScanIt's own
//! `load_adjustments` / `save_adjustments` and its `Setting.MODE`), under ScanIt's names: the
//! enum member names (`NEUTRAL`, `BLACK_WHITE`, ...) and the `adjust/` keys. The Filter
//! section is never kept: it starts empty every time, as in ScanIt.

use scanplus_core::model::ColorMode;
use scanplus_core::process::{Adjustments, ColorBalance, Rotation, Sharpen};
use scanplus_settings::{AdjustSetting, Setting};

use crate::store::Store;

fn mode_name(mode: ColorMode) -> &'static str {
    match mode {
        ColorMode::Color => "COLOR",
        ColorMode::Gray => "GRAY",
        ColorMode::BlackWhite => "BLACK_WHITE",
    }
}

fn balance_name(balance: ColorBalance) -> &'static str {
    match balance {
        ColorBalance::None => "NONE",
        ColorBalance::Neutral => "NEUTRAL",
        ColorBalance::White => "WHITE",
    }
}

fn sharpen_name(sharpen: Sharpen) -> &'static str {
    match sharpen {
        Sharpen::None => "NONE",
        Sharpen::Light => "LIGHT",
        Sharpen::Strong => "STRONG",
    }
}

fn rotation_name(rotation: Rotation) -> &'static str {
    match rotation {
        Rotation::None => "NONE",
        Rotation::Right => "RIGHT",
        Rotation::Half => "HALF",
        Rotation::Left => "LEFT",
    }
}

/// The value of `all` whose name `name` gives as `stored`, if any.
fn parse<T: Copy>(stored: Option<String>, all: &[T], name: fn(T) -> &'static str) -> Option<T> {
    let stored = stored?;
    all.iter().copied().find(|v| name(*v) == stored.trim())
}

/// `value` within `lo ..= hi`, or `default` when it is not a number at all.
fn within(value: f64, lo: f64, hi: f64, default: f64) -> f64 {
    if value.is_finite() {
        value.clamp(lo, hi)
    } else {
        default
    }
}

/// The colour mode kept last time.
#[must_use]
pub fn load_mode(store: &Store) -> ColorMode {
    parse(
        store.text(Setting::Mode),
        &[ColorMode::Color, ColorMode::Gray, ColorMode::BlackWhite],
        mode_name,
    )
    .unwrap_or(ColorMode::Color)
}

/// Keeps the colour mode.
pub fn save_mode(store: &mut Store, mode: ColorMode) {
    store.put_text(Setting::Mode, mode_name(mode));
}

/// The corrections kept last time; Filter (descreen, sharpen) never is.
#[must_use]
pub fn load_adjustments(store: &Store) -> Adjustments {
    let d = Adjustments::default();
    let a = |key| store.text(key);
    Adjustments {
        auto_levels: store.flag(AdjustSetting::AutoLevels, d.auto_levels),
        black_clip: within(
            store.float(AdjustSetting::BlackClip, d.black_clip),
            0.0,
            10.0,
            d.black_clip,
        ),
        white_clip: within(
            store.float(AdjustSetting::WhiteClip, d.white_clip),
            0.0,
            10.0,
            d.white_clip,
        ),
        balance: parse(
            a(AdjustSetting::Balance),
            &[
                ColorBalance::None,
                ColorBalance::Neutral,
                ColorBalance::White,
            ],
            balance_name,
        )
        .unwrap_or(d.balance),
        brightness: store
            .int(AdjustSetting::Brightness, d.brightness)
            .clamp(-100, 100),
        contrast: store
            .int(AdjustSetting::Contrast, d.contrast)
            .clamp(-100, 100),
        gamma: within(
            store.float(AdjustSetting::Gamma, d.gamma),
            0.2,
            5.0,
            d.gamma,
        ),
        descreen: false,
        sharpen: Sharpen::None,
        threshold: store
            .int(AdjustSetting::Threshold, i32::from(d.threshold))
            .clamp(1, 254) as u8,
        rotation: parse(
            a(AdjustSetting::Rotation),
            &[
                Rotation::None,
                Rotation::Right,
                Rotation::Half,
                Rotation::Left,
            ],
            rotation_name,
        )
        .unwrap_or(d.rotation),
        mirror: store.flag(AdjustSetting::Mirror, d.mirror),
        invert: store.flag(AdjustSetting::Invert, d.invert),
        ..d
    }
}

/// Keeps the corrections (ScanIt keeps the Filter's too, but never reads them back).
pub fn save_adjustments(store: &mut Store, adj: &Adjustments) {
    store.put_flag(AdjustSetting::AutoLevels, adj.auto_levels);
    store.put_text(AdjustSetting::BlackClip, &adj.black_clip.to_string());
    store.put_text(AdjustSetting::WhiteClip, &adj.white_clip.to_string());
    store.put_text(AdjustSetting::Brightness, &adj.brightness.to_string());
    store.put_text(AdjustSetting::Contrast, &adj.contrast.to_string());
    store.put_text(AdjustSetting::Gamma, &adj.gamma.to_string());
    store.put_flag(AdjustSetting::Descreen, adj.descreen);
    store.put_text(AdjustSetting::Threshold, &adj.threshold.to_string());
    store.put_flag(AdjustSetting::Mirror, adj.mirror);
    store.put_flag(AdjustSetting::Invert, adj.invert);
    store.put_text(AdjustSetting::Balance, balance_name(adj.balance));
    store.put_text(AdjustSetting::Sharpen, sharpen_name(adj.sharpen));
    store.put_text(AdjustSetting::Rotation, rotation_name(adj.rotation));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrections_and_mode_round_trip_but_the_filter_starts_empty() {
        let mut store = Store::in_memory();
        assert_eq!(load_adjustments(&store), Adjustments::default());
        let adj = Adjustments {
            auto_levels: true,
            balance: ColorBalance::Neutral,
            brightness: 12,
            contrast: -5,
            gamma: 1.25,
            descreen: true,
            sharpen: Sharpen::Strong,
            threshold: 90,
            rotation: Rotation::Left,
            mirror: true,
            invert: true,
            ..Adjustments::default()
        };
        save_adjustments(&mut store, &adj);
        save_mode(&mut store, ColorMode::BlackWhite);
        let back = load_adjustments(&store);
        assert_eq!(
            back,
            Adjustments {
                descreen: false,
                sharpen: Sharpen::None,
                ..adj
            }
        );
        assert_eq!(load_mode(&store), ColorMode::BlackWhite);
    }

    #[test]
    fn nonsense_in_the_file_falls_back_to_the_defaults() {
        let mut store = Store::in_memory();
        store.put_text(AdjustSetting::Gamma, "NaN");
        store.put_text(AdjustSetting::Brightness, "9999");
        store.put_text(AdjustSetting::Balance, "PURPLE");
        let back = load_adjustments(&store);
        assert!(back.gamma.is_finite() && (0.2..=5.0).contains(&back.gamma));
        assert_eq!(back.brightness, 100);
        assert_eq!(back.balance, ColorBalance::None);
    }
}

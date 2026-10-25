//! The layer rule of `AGENTS.md`: a crate may depend only on crates of a lower layer, the
//! crates of [`NO_OUTSIDE`] use no outside crate at all, and each outside crate stays in the
//! layers it is meant for. Reads the `Cargo.toml` files as text, so it needs neither `cargo metadata`
//! nor a parser crate. (Taken over from PDF Touch+.)

use std::fs;
use std::path::PathBuf;

/// One workspace crate and where it sits.
struct Layer {
    /// The crate's name.
    name: &'static str,
    /// 0 is the bottom.
    level: u8,
}

/// The table of `AGENTS.md`. A new crate must be added here, on purpose.
const LAYERS: &[Layer] = &[
    Layer {
        name: "scanplus-core",
        level: 0,
    },
    Layer {
        name: "scanplus-raster",
        level: 1,
    },
    Layer {
        name: "scanplus-canon",
        level: 0,
    },
    Layer {
        name: "scanplus-print",
        level: 0,
    },
    Layer {
        name: "scanplus-settings",
        level: 0,
    },
    Layer {
        name: "scanplus-io",
        level: 2,
    },
    Layer {
        name: "scanplus-device",
        level: 2,
    },
    Layer {
        name: "scanplus-app",
        level: 4,
    },
];

/// Crates above layer 0 that still use no outside crate (layer 0 uses none at all, and has
/// no lower layer to use either).
const NO_OUTSIDE: &[&str] = &["scanplus-raster"];

/// Outside crates that belong to some layers only: (dependency, the levels that may use it).
const CONFINED: &[(&str, &[u8])] = &[
    ("slint", &[4]),
    ("slint-build", &[4]),
    ("rfd", &[4]),
    ("clipboard-win", &[4]),
    ("winresource", &[4]),
    ("winit", &[4]),
    ("egui", &[4]),
    ("eframe", &[4]),
    ("windows", &[2]),
    ("windows-sys", &[2, 4]),
    ("image", &[2]),
    ("png", &[2]),
    ("tiff", &[2]),
    ("fax", &[2]),
    ("pdf-writer", &[2]),
    ("miniz_oxide", &[2]),
];

/// The folder that holds the workspace `Cargo.toml`.
fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

/// The dependency names a manifest lists, of every kind.
fn dependencies(manifest: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut inside = false;
    for line in manifest.lines() {
        let line = line.trim();
        if let Some(header) = line.strip_prefix('[') {
            let header = header.trim_end_matches(']');
            inside = header.ends_with("dependencies");
            continue;
        }
        if inside
            && !line.is_empty()
            && !line.starts_with('#')
            && let Some((name, _)) = line.split_once('=')
        {
            names.push(name.trim().to_string());
        }
    }
    names
}

fn manifest_of(layer: &Layer) -> String {
    let path = workspace_root()
        .join("crates")
        .join(layer.name)
        .join("Cargo.toml");
    fs::read_to_string(&path).expect("the manifest is readable")
}

fn level_of(name: &str) -> Option<u8> {
    LAYERS
        .iter()
        .find(|layer| layer.name == name)
        .map(|layer| layer.level)
}

#[test]
fn every_crate_is_in_the_table() {
    let crates = workspace_root().join("crates");
    let mut found = Vec::new();
    for entry in fs::read_dir(&crates).expect("the crates folder is there") {
        let entry = entry.expect("a directory entry");
        if entry.path().join("Cargo.toml").is_file() {
            found.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    for name in &found {
        assert!(
            level_of(name).is_some(),
            "{name} is not in the layer table (AGENTS.md and tests/layers.rs)"
        );
    }
    for layer in LAYERS {
        assert!(
            found.iter().any(|name| name == layer.name),
            "{} is in the layer table but not in crates/",
            layer.name
        );
    }
}

#[test]
fn a_crate_depends_on_lower_layers_only() {
    for layer in LAYERS {
        for dependency in dependencies(&manifest_of(layer)) {
            if let Some(level) = level_of(&dependency) {
                assert!(
                    level < layer.level,
                    "{} (layer {}) depends on {dependency} (layer {level}): only a lower layer is allowed",
                    layer.name,
                    layer.level
                );
            }
        }
    }
}

#[test]
fn outside_crates_stay_in_their_layer() {
    for layer in LAYERS {
        for dependency in dependencies(&manifest_of(layer)) {
            for (confined, levels) in CONFINED {
                if dependency == *confined {
                    assert!(
                        levels.contains(&layer.level),
                        "{} uses {dependency}, which belongs to layers {levels:?} only",
                        layer.name
                    );
                }
            }
        }
    }
}

#[test]
fn the_pure_crates_have_no_outside_dependencies() {
    for layer in LAYERS {
        let pure = layer.level == 0 || NO_OUTSIDE.contains(&layer.name);
        if !pure {
            continue;
        }
        for dependency in dependencies(&manifest_of(layer)) {
            assert!(
                level_of(&dependency).is_some(),
                "{} may use only workspace crates, not {dependency}",
                layer.name
            );
        }
    }
}

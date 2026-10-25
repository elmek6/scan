//! The Canon imageCLASS models we know: product ids, names and the bed size in pixels at 75 dpi.

/// USB vendor id of Canon.
pub const CANON_VID: u16 = 0x04A9;

/// Resolutions (dpi) a scanner may offer; each model keeps those up to its maximum.
pub const RESOLUTIONS: [u32; 7] = [75, 100, 150, 200, 300, 600, 1200];

/// Millimetres in one inch.
const MM_PER_INCH: f64 = 25.4;

/// One scanner model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    /// Name shown to the user.
    pub name: &'static str,
    /// USB product id.
    pub pid: u16,
    /// Highest resolution in dpi.
    pub max_dpi: u32,
    /// Bed width in pixels at 75 dpi.
    pub width_75: u32,
    /// Bed height in pixels at 75 dpi.
    pub height_75: u32,
    /// True when the model has a document feeder.
    pub has_adf: bool,
}

/// The models we know.
pub const MODELS: [Model; 3] = [
    Model {
        name: "Canon MF4010",
        pid: 0x26B4,
        max_dpi: 600,
        width_75: 640,
        height_75: 877,
        has_adf: false,
    },
    Model {
        name: "Canon MF4100",
        pid: 0x26A3,
        max_dpi: 600,
        width_75: 640,
        height_75: 877,
        has_adf: true,
    },
    Model {
        name: "Canon MF3200",
        pid: 0x2684,
        max_dpi: 600,
        width_75: 640,
        height_75: 877,
        has_adf: false,
    },
];

/// The model with this product id, if we know it.
pub fn find_model(pid: u16) -> Option<&'static Model> {
    MODELS.iter().find(|model| model.pid == pid)
}

/// The model for a USB vendor and product id; None for any other device.
pub fn identify(vid: u16, pid: u16) -> Option<&'static Model> {
    if vid == CANON_VID {
        find_model(pid)
    } else {
        None
    }
}

impl Model {
    /// The resolutions (dpi) this model offers: those up to its maximum.
    pub fn resolutions(&self) -> Vec<u32> {
        RESOLUTIONS
            .into_iter()
            .filter(|dpi| *dpi <= self.max_dpi)
            .collect()
    }

    /// The bed size in millimetres: (width, height).
    pub fn bed_mm(&self) -> (f64, f64) {
        (
            f64::from(self.width_75) / 75.0 * MM_PER_INCH,
            f64::from(self.height_75) / 75.0 * MM_PER_INCH,
        )
    }

    /// The bed size in pixels at `dpi`, rounded down.
    pub fn max_pixels(&self, dpi: u32) -> (u32, u32) {
        (
            self.width_75.saturating_mul(dpi) / 75,
            self.height_75.saturating_mul(dpi) / 75,
        )
    }
}

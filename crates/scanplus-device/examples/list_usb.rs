//! Lists the USB scanners the Canon backend finds and opens each one. With `--scan` it also
//! scans the whole bed at 75 dpi and reports only the size and the mean grey value: the picture
//! is personal and is neither saved nor shown.

use std::io::{self, Write};

use scanplus_core::model::{ColorMode, ScanRequest};
use scanplus_device::{Backend, CanonBackend, never_cancelled};

fn main() -> io::Result<()> {
    let scan = std::env::args().any(|arg| arg == "--scan");
    let mut out = io::stdout();
    let args: Vec<String> = std::env::args().collect();
    let dpi = args
        .iter()
        .position(|a| a == "--dpi")
        .and_then(|i| args.get(i + 1))
        .and_then(|d| d.parse().ok())
        .unwrap_or(75);
    if std::env::args().any(|arg| arg == "--recover") {
        for recovery in scanplus_device::recover_all() {
            writeln!(out, "{}", recovery.note)?;
        }
        return Ok(());
    }
    let backend = CanonBackend;
    let devices = backend.devices();
    writeln!(out, "{} USB scanner(s)", devices.len())?;
    for info in devices {
        let scanner = match backend.open(&info) {
            Ok(scanner) => scanner,
            Err(error) => {
                writeln!(out, "{}: {error:?}", info.name)?;
                continue;
            }
        };
        let caps = scanner.capabilities();
        writeln!(
            out,
            "{}  {}  bed {:.1} x {:.1} mm, dpi {:?}",
            info.name, info.device_id, caps.bed_w, caps.bed_h, caps.resolutions
        )?;
        if !scan {
            continue;
        }
        let request = ScanRequest::new(dpi, ColorMode::Color);
        let mut last = -1.0;
        let result = scanner.scan(
            request,
            &mut |p| {
                if p.fraction - last >= 0.25 || p.fraction == 0.0 {
                    last = p.fraction;
                    let _ = writeln!(io::stdout(), "  {} {:.0}%", p.phase, p.fraction * 100.0);
                }
            },
            &never_cancelled,
        );
        match result {
            Ok(pictures) => {
                for p in pictures {
                    let sum: u64 = p.data.iter().map(|b| u64::from(*b)).sum();
                    let mean = sum as f64 / p.data.len().max(1) as f64;
                    let min = p.data.iter().min().copied().unwrap_or(0);
                    let max = p.data.iter().max().copied().unwrap_or(0);
                    let dark = p.data.iter().filter(|b| **b < 200).count();
                    writeln!(
                        out,
                        "  picture {} x {}, mean {mean:.1}, min {min}, max {max}, dark {dark}",
                        p.width, p.height
                    )?;
                }
            }
            Err(error) => writeln!(out, "  scan failed: {error:?}")?,
        }
    }
    Ok(())
}

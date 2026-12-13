//! The Canon imageCLASS scanners (MF4010 and relatives) driven directly over USB, instead of
//! through Canon's WIA driver (Python: `core/canon_iclass.py`). The protocol is in
//! `scanplus-canon`; the Windows pipe in [`crate::usbscan`].

use std::time::{Duration, Instant};

use scanplus_canon::{
    Model, Session, SessionError, find_model, identify, line_len, planar_to_rgb, raw_width,
    scan_param_block,
};
use scanplus_core::model::{BackendKind, Capabilities, ColorMode, DeviceInfo, ScanRequest, Source};
use scanplus_raster::{ColorSpace, Picture};

use crate::scanner::{Backend, Recovery, ScanError, ScanProgress, Scanner};
use crate::usbscan::{UsbScanPort, device_ids, reset_pipes, scanner_paths};

/// How often the lines scanned so far are reported, to be shown.
const LIVE_EVERY: Duration = Duration::from_millis(400);

/// The whole lines received so far as a picture; `None` while there is not one line yet.
/// `raw_w` is the width of a line in the scanner's memory, `width` what is kept of it.
fn to_picture(data: &[u8], raw_w: usize, width: usize, color: bool) -> Option<Picture> {
    let planes = if color { 3 } else { 1 };
    let line = raw_w.checked_mul(planes)?;
    let lines = data.len().checked_div(line).filter(|lines| *lines > 0)?;
    let raw = data.get(..lines.checked_mul(line)?)?;
    let (interleaved, space);
    let source = if color {
        interleaved = planar_to_rgb(raw, lines, raw_w).ok()?;
        space = ColorSpace::Rgb;
        interleaved.as_slice()
    } else {
        space = ColorSpace::Gray;
        raw
    };
    let row_in = raw_w.checked_mul(planes)?;
    let row_out = width.checked_mul(planes)?;
    let mut pixels = Vec::with_capacity(row_out.checked_mul(lines)?);
    for row in source.chunks_exact(row_in) {
        pixels.extend_from_slice(row.get(..row_out)?);
    }
    Some(Picture::from_bytes(
        u32::try_from(width).ok()?,
        u32::try_from(lines).ok()?,
        space,
        pixels,
    ))
}

/// The picture of a running scan, converted a piece at a time: each update converts only the
/// lines that came in since the last one, so a big scan does not convert all of its data again
/// and again while the scanner waits to be read.
struct LivePicture {
    raw_w: usize,
    width: usize,
    color: bool,
    lines: usize,
    pixels: Vec<u8>,
}

impl LivePicture {
    fn new(raw_w: usize, width: usize, color: bool) -> Self {
        Self {
            raw_w,
            width,
            color,
            lines: 0,
            pixels: Vec::new(),
        }
    }

    /// The whole lines of `so_far` as a picture; `None` while there is none.
    fn update(&mut self, so_far: &[u8]) -> Option<Picture> {
        let line = self.raw_w.checked_mul(if self.color { 3 } else { 1 })?;
        let start = self.lines.checked_mul(line)?;
        if let Some(new) = so_far
            .get(start..)
            .and_then(|rest| to_picture(rest, self.raw_w, self.width, self.color))
        {
            self.lines = self.lines.checked_add(new.height as usize)?;
            self.pixels.extend_from_slice(&new.data);
        }
        (self.lines > 0).then(|| {
            Picture::from_bytes(
                u32::try_from(self.width).unwrap_or(u32::MAX),
                u32::try_from(self.lines).unwrap_or(u32::MAX),
                if self.color {
                    ColorSpace::Rgb
                } else {
                    ColorSpace::Gray
                },
                self.pixels.clone(),
            )
        })
    }
}

fn capabilities(model: &Model) -> Capabilities {
    let (bed_w, bed_h) = model.bed_mm();
    Capabilities {
        bed_w,
        bed_h,
        resolutions: model.resolutions(),
        color_modes: vec![ColorMode::Color, ColorMode::Gray, ColorMode::BlackWhite],
        sources: if model.has_adf {
            vec![Source::Flatbed, Source::Feeder]
        } else {
            vec![Source::Flatbed]
        },
        has_brightness: false,
    }
}

fn scan_error(error: SessionError) -> ScanError {
    ScanError::Failed(error.to_string())
}

/// An opened Canon scanner; the port is opened for each scan and closed after it.
pub struct CanonScanner {
    path: String,
    model: Model,
    caps: Capabilities,
}

impl Scanner for CanonScanner {
    fn capabilities(&self) -> &Capabilities {
        &self.caps
    }

    fn scan(
        &self,
        request: ScanRequest,
        progress: &mut dyn FnMut(&ScanProgress),
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<Picture>, ScanError> {
        let dpi = self.caps.nearest_resolution(request.dpi);
        let color = request.mode == ColorMode::Color;
        let area = request
            .area
            .unwrap_or(self.caps.bed())
            .clamped(self.caps.bed_w, self.caps.bed_h);
        let (x, y, w, h) = area.to_pixels(f64::from(dpi));
        let (max_w, max_h) = self.model.max_pixels(dpi);
        let to_u32 = |value: i64| u32::try_from(value.max(0)).unwrap_or(u32::MAX);
        let (x, y) = (
            to_u32(x).min(max_w.saturating_sub(1)),
            to_u32(y).min(max_h.saturating_sub(1)),
        );
        let w = to_u32(w).min(max_w - x).max(1);
        let h = to_u32(h).min(max_h - y).max(1);
        let raw_w = raw_width(w).map_err(|e| ScanError::Failed(e.to_string()))?;
        let line = line_len(raw_w, color).map_err(|e| ScanError::Failed(e.to_string()))?;
        let want = line
            .checked_mul(h as usize)
            .ok_or_else(|| ScanError::Failed("The area is too large.".to_owned()))?;
        let dpi16 =
            u16::try_from(dpi).map_err(|_| ScanError::Failed("Bad resolution.".to_owned()))?;
        let param = scan_param_block(dpi16, dpi16, x, y, raw_w, h, color);

        progress(&ScanProgress {
            fraction: 0.0,
            phase: "Waking the scanner",
            partial: Picture::filled(1, 1, ColorSpace::Gray, &[255]),
            total_lines: h,
        });
        let mut last_live = Instant::now()
            .checked_sub(LIVE_EVERY)
            .unwrap_or_else(Instant::now);
        let mut live_every = LIVE_EVERY;
        let mut attempt = |progress: &mut dyn FnMut(&ScanProgress)| {
            let port = UsbScanPort::open(&self.path).map_err(SessionError::from)?;
            let mut live = LivePicture::new(raw_w as usize, w as usize, color);
            let mut session = Session::new(port);
            session.expected_len = want;
            let _priority = crate::usbscan::HighPriority::now();
            let result = session.acquire(
                request.source == Source::Feeder,
                &param,
                &mut |so_far| {
                    let now = Instant::now();
                    if now.duration_since(last_live) < live_every {
                        return;
                    }
                    if let Some(partial) = live.update(so_far) {
                        // The reading must never wait long on the picture: past a tenth of
                        // the time, it is made less often.
                        live_every = LIVE_EVERY.max(now.elapsed() * 10);
                        last_live = Instant::now();
                        progress(&ScanProgress {
                            fraction: (so_far.len() as f64 / want as f64).min(1.0),
                            phase: "Scanning",
                            partial,
                            total_lines: h,
                        });
                    }
                },
                cancelled,
            );
            if std::env::var_os("SCANPLUS_TRACE").is_some() {
                for line in &session.trace {
                    eprintln!("{line}");
                }
            }
            result
        };
        let data = match attempt(progress) {
            // A scanner left stuck by an earlier cut-off scan does not answer the first
            // command: clear its pipes, empty it and try once more.
            Err(SessionError::Timeout) => {
                let _ = recover_path(&self.path);
                attempt(progress)
            }
            other => other,
        };
        let data = data.map_err(|error| {
            // Whatever went wrong, do not leave the scanner stuck for the next scan: clear the
            // pipes, empty what is still coming, abort. If it stays silent, say so.
            if recover_path(&self.path).answers {
                scan_error(error)
            } else {
                ScanError::Stuck(scan_error(error).to_string())
            }
        })?;

        match to_picture(&data, raw_w as usize, w as usize, color) {
            None if cancelled() => Err(ScanError::Cancelled),
            None => Err(ScanError::Failed("The scanner sent no image.".to_owned())),
            Some(picture) if cancelled() => Ok(vec![picture.padded_to_height(h)]),
            Some(picture) => Ok(vec![picture]),
        }
    }
}

/// Tries to bring back a Canon left stuck by a cut-off scan, without switching it off: resets
/// the USB pipes, empties what is still coming, aborts, asks the status. One per device.
pub fn recover_all() -> Vec<Recovery> {
    find_ports()
        .into_iter()
        .map(|(path, model)| {
            let mut recovery = recover_path(&path);
            recovery.note = format!("{}: {}", model.name, recovery.note);
            recovery
        })
        .collect()
}

/// [`recover_all`] for the device at `path`.
fn recover_path(path: &str) -> Recovery {
    let pipes = match reset_pipes(path) {
        Ok(()) => "pipes reset".to_owned(),
        Err(why) => format!("pipe reset refused: {why}"),
    };
    let (answers, answer) = match UsbScanPort::open(path) {
        Ok(port) => match Session::new(port).recover() {
            Ok(_) => (true, "answers again".to_owned()),
            Err(error) => (false, format!("still silent: {error}")),
        },
        Err(error) => (false, format!("cannot open: {error:?}")),
    };
    Recovery {
        answers,
        note: format!("{pipes}; {answer}"),
    }
}

/// Every Canon we know, by asking each candidate path for its vendor and product id.
fn find_ports() -> Vec<(String, Model)> {
    scanner_paths()
        .into_iter()
        .filter_map(|path| {
            let (vid, pid) = device_ids(&path)?;
            identify(vid, pid)?;
            let model = *find_model(pid)?;
            Some((path, model))
        })
        .collect()
}

/// The backend that finds Canon scanners on USB.
#[derive(Default)]
pub struct CanonBackend;

impl Backend for CanonBackend {
    fn kind(&self) -> BackendKind {
        BackendKind::Usb
    }

    fn devices(&self) -> Vec<DeviceInfo> {
        let ports = find_ports();
        ports
            .iter()
            .enumerate()
            .map(|(i, (path, model))| {
                let same = ports.iter().filter(|(_, m)| m.name == model.name);
                let before = ports
                    .iter()
                    .take(i)
                    .filter(|(_, m)| m.name == model.name)
                    .count();
                let name = if same.count() > 1 {
                    format!("{} ({})", model.name, before + 1)
                } else {
                    model.name.to_owned()
                };
                DeviceInfo {
                    device_id: path.clone(),
                    name,
                    backend: BackendKind::Usb,
                }
            })
            .collect()
    }

    fn recover(&self) -> Vec<Recovery> {
        recover_all()
    }

    fn open(&self, info: &DeviceInfo) -> Result<Box<dyn Scanner>, ScanError> {
        find_ports()
            .into_iter()
            .find(|(path, _)| *path == info.device_id)
            .map(|(path, model)| {
                Box::new(CanonScanner {
                    caps: capabilities(&model),
                    path,
                    model,
                }) as Box<dyn Scanner>
            })
            .ok_or_else(|| ScanError::Failed("The scanner is no longer connected.".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_live_picture_grows_like_the_whole_one() {
        let data: Vec<u8> = (0..60).collect(); // 5 colour lines of 4 raw pixels
        let mut live = LivePicture::new(4, 3, true);
        assert!(live.update(&data[..10]).is_none());
        let first = live.update(&data[..30]).expect("two lines");
        assert_eq!(first.height, 2);
        let all = live.update(&data).expect("five lines");
        assert_eq!(all, to_picture(&data, 4, 3, true).expect("whole"));
    }

    #[test]
    fn gray_lines_are_cut_to_the_width() {
        // two lines of 4 raw pixels, 3 kept; a half line is left out
        let data = [1, 2, 3, 9, 4, 5, 6, 9, 7, 7];
        let picture = to_picture(&data, 4, 3, false).expect("two lines");
        assert_eq!((picture.width, picture.height), (3, 2));
        assert_eq!(picture.data, [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn colour_planes_become_pixels() {
        // one line of 2 raw pixels: red plane, green plane, blue plane; 1 pixel kept
        let data = [10, 11, 20, 21, 30, 31];
        let picture = to_picture(&data, 2, 1, true).expect("one line");
        assert_eq!(picture.space, ColorSpace::Rgb);
        assert_eq!(picture.data, [10, 20, 30]);
    }

    #[test]
    fn less_than_one_line_is_no_picture() {
        assert!(to_picture(&[1, 2], 4, 3, false).is_none());
    }

    #[test]
    fn caps_follow_the_model() {
        let model = *find_model(0x26B4).expect("MF4010");
        let caps = capabilities(&model);
        assert_eq!(caps.resolutions, vec![75, 100, 150, 200, 300, 600]);
        assert_eq!(caps.sources, vec![Source::Flatbed]);
    }
}

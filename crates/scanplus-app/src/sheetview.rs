//! How the sheet preview of the Print window is looked at: the whole sheet, or magnified and
//! pushed about (PDF Touch+'s own `printdialog.rs`). No drawing here.

/// The size of the preview.
pub const PREVIEW: (f32, f32) = (300.0, 396.0);
/// Room left around the sheet for its measurements: left and right, top and bottom.
const MARGIN: (f32, f32) = (40.0, 34.0);
/// The most the preview is magnified (1 shows the whole sheet).
const ZOOM_MAX: f32 = 8.0;
/// The magnifications the list under the preview offers, in percent.
const ZOOMS: [u32; 7] = [100, 125, 150, 200, 300, 400, 500];
/// What a click magnifies to until another percentage is chosen.
const CLICK_ZOOM: f32 = 5.0;

/// Where the paper stands in the preview.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// Preview pixels per point of paper.
    pub scale: f32,
    /// The paper's top left corner.
    pub offset: (f32, f32),
    /// The paper's size.
    pub size: (f32, f32),
}

/// The whole sheet of `paper` (points), centred, with room for its measurements.
#[must_use]
pub fn fitted(paper: (f64, f64)) -> Fit {
    let room = (PREVIEW.0 - MARGIN.0 * 2.0, PREVIEW.1 - MARGIN.1 * 2.0);
    let (w, h) = (paper.0 as f32, paper.1 as f32);
    let scale = if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 {
        (room.0 / w).min(room.1 / h).max(0.01)
    } else {
        0.01
    };
    let size = (w * scale, h * scale);
    Fit {
        scale,
        offset: ((PREVIEW.0 - size.0) / 2.0, (PREVIEW.1 - size.1) / 2.0),
        size,
    }
}

/// The magnification of the preview and how far the sheet was pushed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SheetView {
    zoom: f32,
    /// The magnification a click goes to: the last one chosen.
    level: f32,
    /// How far the sheet was pushed from the middle.
    pan: (f32, f32),
}

impl Default for SheetView {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            level: CLICK_ZOOM,
            pan: (0.0, 0.0),
        }
    }
}

impl SheetView {
    /// Whether less than the whole sheet is seen.
    #[must_use]
    pub fn magnified(&self) -> bool {
        self.zoom > 1.0
    }

    /// How much finer than for the whole sheet the pictures should be made: a few steps, so
    /// that they are not made again at every turn of the wheel.
    #[must_use]
    pub fn detail(&self) -> f32 {
        [1.0, 2.0, 4.0]
            .into_iter()
            .find(|step| self.zoom <= *step)
            .unwrap_or(ZOOM_MAX)
    }

    fn percent(&self) -> u32 {
        (self.zoom * 100.0).round() as u32
    }

    /// The percentages of the list, the present one among them.
    #[must_use]
    pub fn percents(&self) -> Vec<u32> {
        let mut all = ZOOMS.to_vec();
        if !all.contains(&self.percent()) {
            all.push(self.percent());
            all.sort_unstable();
        }
        all
    }

    /// The line of [`SheetView::percents`] that is on.
    #[must_use]
    pub fn chosen(&self) -> usize {
        let now = self.percent();
        self.percents().iter().position(|p| *p == now).unwrap_or(0)
    }

    /// Line `at` of the list was chosen.
    pub fn choose(&mut self, at: usize, paper: (f64, f64)) {
        if let Some(percent) = self.percents().get(at) {
            self.set_zoom(*percent as f32 / 100.0, paper);
        }
    }

    /// The wheel turned by `notches`.
    pub fn wheel(&mut self, notches: f32, paper: (f64, f64)) {
        if notches.is_finite() {
            let zoom = self.zoom * 1.15_f32.powf(notches.clamp(-4.0, 4.0));
            self.set_zoom(zoom, paper);
        }
    }

    fn set_zoom(&mut self, zoom: f32, paper: (f64, f64)) {
        if !zoom.is_finite() {
            return;
        }
        let zoom = zoom.clamp(1.0, ZOOM_MAX);
        let change = zoom / self.zoom;
        self.zoom = zoom;
        if zoom > 1.0 {
            self.level = zoom;
        }
        self.pan_to((self.pan.0 * change, self.pan.1 * change), paper);
    }

    /// A click: from the whole sheet to the chosen magnification, the point clicked in the
    /// middle; from any magnification back to the whole sheet.
    pub fn click(&mut self, at: (f32, f32), paper: (f64, f64)) {
        if self.magnified() {
            self.set_zoom(1.0, paper);
            return;
        }
        let fit = fitted(paper);
        let part = |at: f32, from: f32, side: f32| {
            if side > 0.0 && at.is_finite() {
                ((at - from) / side).clamp(0.0, 1.0)
            } else {
                0.5
            }
        };
        let u = part(at.0, fit.offset.0, fit.size.0);
        let v = part(at.1, fit.offset.1, fit.size.1);
        self.set_zoom(self.level, paper);
        self.pan_to(
            (
                fit.size.0 * self.zoom * (0.5 - u),
                fit.size.1 * self.zoom * (0.5 - v),
            ),
            paper,
        );
    }

    /// Pushes the magnified sheet by this many preview pixels.
    pub fn pan_by(&mut self, by: (f32, f32), paper: (f64, f64)) {
        self.pan_to((self.pan.0 + by.0, self.pan.1 + by.1), paper);
    }

    /// The sheet's edges stop near the preview's; a sheet that fits stays centred.
    fn pan_to(&mut self, pan: (f32, f32), paper: (f64, f64)) {
        let size = fitted(paper).size;
        let kept = |pan: f32, side: f32, room: f32| {
            let limit = if self.magnified() {
                ((side * self.zoom - room) / 2.0 + 10.0).max(0.0)
            } else {
                0.0
            };
            if pan.is_finite() {
                pan.clamp(-limit, limit)
            } else {
                0.0
            }
        };
        self.pan = (
            kept(pan.0, size.0, PREVIEW.0),
            kept(pan.1, size.1, PREVIEW.1),
        );
    }

    /// Where the sheet stands now.
    #[must_use]
    pub fn fit(&self, paper: (f64, f64)) -> Fit {
        let whole = fitted(paper);
        let size = (whole.size.0 * self.zoom, whole.size.1 * self.zoom);
        Fit {
            scale: whole.scale * self.zoom,
            offset: (
                (PREVIEW.0 - size.0) / 2.0 + self.pan.0,
                (PREVIEW.1 - size.1) / 2.0 + self.pan.1,
            ),
            size,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A4: (f64, f64) = (595.0, 842.0);

    #[test]
    fn a_click_magnifies_about_its_point_and_a_second_one_goes_back() {
        let mut view = SheetView::default();
        let whole = view.fit(A4);
        view.click((whole.offset.0 + whole.size.0 / 2.0, 198.0), A4);
        assert!(view.magnified());
        let fit = view.fit(A4);
        assert!((fit.scale / whole.scale - 5.0).abs() < 1e-4);
        assert!((fit.offset.0 + fit.size.0 / 2.0 - PREVIEW.0 / 2.0).abs() < 0.1);
        view.click((10.0, 10.0), A4);
        assert_eq!(view.fit(A4), whole);
    }

    #[test]
    fn the_sheet_cannot_be_pushed_out_of_sight() {
        let mut view = SheetView::default();
        view.pan_by((500.0, 500.0), A4);
        assert_eq!(view.fit(A4), fitted(A4), "a whole sheet stays centred");
        view.choose(4, A4);
        view.pan_by((9000.0, f32::NAN), A4);
        let fit = view.fit(A4);
        assert!(fit.offset.0 <= 10.01 && fit.offset.0 + fit.size.0 > PREVIEW.0);
    }

    #[test]
    fn the_wheel_keeps_its_limits_and_the_list_shows_its_percentage() {
        let mut view = SheetView::default();
        view.wheel(1.0, A4);
        assert_eq!(view.percents().get(view.chosen()), Some(&115));
        for _ in 0..20 {
            view.wheel(4.0, A4);
        }
        assert_eq!(view.percents().get(view.chosen()), Some(&800));
        for _ in 0..20 {
            view.wheel(-4.0, A4);
        }
        assert_eq!((view.chosen(), view.magnified()), (0, false));
        view.wheel(f32::NAN, A4);
        assert_eq!(view.chosen(), 0);
    }

    #[test]
    fn a_broken_paper_size_does_no_harm() {
        for paper in [(0.0, 0.0), (f64::NAN, 1.0), (f64::INFINITY, 1.0)] {
            let mut view = SheetView::default();
            view.click((5.0, 5.0), paper);
            assert!(view.fit(paper).scale.is_finite());
        }
    }
}

//! What the mouse does on a shown scan, without Slint (ScanIt's own `scan_pane.ScanPane`): in
//! Measure mode a drag lays a new ruler (Shift keeps it level or upright); otherwise a click
//! on a ruler chooses it, its end points can then be dragged, dragging the ruler itself moves
//! it, Delete removes it. In line mode (Straighten, Resize Picture to Ruler) a drag draws a
//! line from a start to an end point. All points are in pixels of the finished scan.

use scanplus_core::rulers::{MIN_LENGTH_MM, Ruler, band_px};

/// What a press on the scan starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PressMode {
    /// Draw a line (to straighten or resize by).
    Line,
    /// Lay a new ruler with this calibration.
    Measure(Ruler),
    /// Choose, move or reshape a ruler.
    Select,
}

/// What part of a ruler is being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragKind {
    New,
    Start,
    End,
    Move,
}

#[derive(Debug, Clone)]
struct Drag {
    kind: DragKind,
    index: usize,
    start: (f64, f64),
    before: Ruler,
    rulers: Vec<Ruler>,
}

/// What letting go (or Delete) did.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Nothing to keep.
    Nothing,
    /// A line was drawn.
    Line(Ruler),
    /// The scan's rulers are now these; `added` when a new one was laid.
    Rulers {
        /// Every ruler of the scan.
        rulers: Vec<Ruler>,
        /// Whether a new ruler was laid.
        added: bool,
    },
}

/// The mouse's state on the shown scan.
#[derive(Debug, Clone, Default)]
pub struct Gestures {
    /// The chosen ruler, by its place in the scan's list.
    pub chosen: Option<usize>,
    /// The line being drawn, or drawn and waiting for its menu.
    pub line: Option<Ruler>,
    drag: Option<Drag>,
}

/// With Shift the end stays level or upright with the fixed point.
fn levelled(fixed: (f64, f64), x: f64, y: f64, level: bool) -> (f64, f64) {
    if !level {
        return (x, y);
    }
    if (x - fixed.0).abs() >= (y - fixed.1).abs() {
        (x, fixed.1)
    } else {
        (fixed.0, y)
    }
}

/// The ruler under `p` (its line or its band), the top one first; `grab` is how near counts,
/// in picture pixels.
#[must_use]
pub fn ruler_at(rulers: &[Ruler], p: (f64, f64), dpi: f64, grab: f64) -> Option<usize> {
    rulers.iter().enumerate().rev().find_map(|(i, r)| {
        let length = r.length_px();
        if length < 1e-9 {
            return None;
        }
        let (ux, uy) = ((r.x2 - r.x1) / length, (r.y2 - r.y1) / length);
        let (rx, ry) = (p.0 - r.x1, p.1 - r.y1);
        let along = rx * ux + ry * uy;
        let across = -rx * uy + ry * ux;
        let band = band_px(length, r.px_per_mm(dpi));
        (along >= -grab && along <= length + grab && across >= -grab && across <= band + grab)
            .then_some(i)
    })
}

impl Gestures {
    /// Forgets everything (another scan is shown).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The rulers to draw now: those being dragged, else the scan's own.
    #[must_use]
    pub fn rulers<'a>(&'a self, own: &'a [Ruler]) -> &'a [Ruler] {
        self.drag.as_ref().map_or(own, |d| d.rulers.as_slice())
    }

    /// Whether a drag is under way.
    #[must_use]
    pub fn dragging(&self) -> bool {
        self.drag.is_some() || self.line.is_some()
    }

    /// The button went down at `p` on a scan with `rulers`.
    pub fn press(&mut self, mode: PressMode, p: (f64, f64), rulers: &[Ruler], dpi: f64, grab: f64) {
        self.drag = None;
        match mode {
            PressMode::Line => {
                self.line = Some(Ruler::new(p.0, p.1, p.0, p.1));
            }
            PressMode::Measure(template) => {
                let mut all = rulers.to_vec();
                let new = Ruler {
                    x1: p.0,
                    y1: p.1,
                    x2: p.0,
                    y2: p.1,
                    ..template
                };
                all.push(new);
                let index = all.len() - 1;
                self.chosen = Some(index);
                self.drag = Some(Drag {
                    kind: DragKind::New,
                    index,
                    start: p,
                    before: new,
                    rulers: all,
                });
            }
            PressMode::Select => {
                self.line = None;
                if let Some((index, kind)) = self.end_at(p, rulers, grab) {
                    if let Some(before) = rulers.get(index).copied() {
                        self.drag = Some(Drag {
                            kind,
                            index,
                            start: p,
                            before,
                            rulers: rulers.to_vec(),
                        });
                    }
                    return;
                }
                self.chosen = ruler_at(rulers, p, dpi, grab);
                if let Some(index) = self.chosen
                    && let Some(before) = rulers.get(index).copied()
                {
                    self.drag = Some(Drag {
                        kind: DragKind::Move,
                        index,
                        start: p,
                        before,
                        rulers: rulers.to_vec(),
                    });
                }
            }
        }
    }

    /// One of the chosen ruler's end points under `p`.
    fn end_at(&self, p: (f64, f64), rulers: &[Ruler], grab: f64) -> Option<(usize, DragKind)> {
        let index = self.chosen?;
        let r = rulers.get(index)?;
        let near = |x: f64, y: f64| (x - p.0).hypot(y - p.1) <= grab * 1.25;
        if near(r.x1, r.y1) {
            Some((index, DragKind::Start))
        } else if near(r.x2, r.y2) {
            Some((index, DragKind::End))
        } else {
            None
        }
    }

    /// The mouse moved to `p` with the button down.
    pub fn moved(&mut self, p: (f64, f64), level: bool) {
        if let Some(line) = &mut self.line {
            let (x, y) = levelled((line.x1, line.y1), p.0, p.1, level);
            line.x2 = x;
            line.y2 = y;
            return;
        }
        let Some(drag) = &mut self.drag else {
            return;
        };
        let b = drag.before;
        let new = match drag.kind {
            DragKind::Move => b.moved(p.0 - drag.start.0, p.1 - drag.start.1),
            DragKind::New | DragKind::End => {
                let (x, y) = levelled((b.x1, b.y1), p.0, p.1, level);
                Ruler { x2: x, y2: y, ..b }
            }
            DragKind::Start => {
                let (x, y) = levelled((b.x2, b.y2), p.0, p.1, level);
                Ruler { x1: x, y1: y, ..b }
            }
        };
        if let Some(r) = drag.rulers.get_mut(drag.index) {
            *r = new;
        }
    }

    /// The button came up; `grab` is how far counts as a drag, in picture pixels.
    pub fn release(&mut self, dpi: f64, grab: f64) -> Outcome {
        if let Some(line) = self.line {
            if line.length_px() < 2.0 * grab {
                // a click: no line
                self.line = None;
                return Outcome::Nothing;
            }
            return Outcome::Line(line);
        }
        let Some(drag) = self.drag.take() else {
            return Outcome::Nothing;
        };
        let Some(now) = drag.rulers.get(drag.index).copied() else {
            return Outcome::Nothing;
        };
        if drag.kind == DragKind::New && now.length_mm(dpi) < MIN_LENGTH_MM {
            // a click without dragging adds nothing
            self.chosen = None;
            return Outcome::Nothing;
        }
        if now != drag.before || drag.kind == DragKind::New {
            return Outcome::Rulers {
                rulers: drag.rulers,
                added: drag.kind == DragKind::New,
            };
        }
        Outcome::Nothing
    }

    /// Delete: the chosen ruler goes.
    pub fn delete(&mut self, rulers: &[Ruler]) -> Outcome {
        let Some(index) = self.chosen.take() else {
            return Outcome::Nothing;
        };
        if index >= rulers.len() {
            return Outcome::Nothing;
        }
        let mut left = rulers.to_vec();
        left.remove(index);
        Outcome::Rulers {
            rulers: left,
            added: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DPI: f64 = 254.0; // 10 px per mm

    #[test]
    fn measure_lays_a_ruler_and_a_click_lays_none() {
        let mut g = Gestures::default();
        g.press(
            PressMode::Measure(Ruler::new(0.0, 0.0, 0.0, 0.0)),
            (10.0, 10.0),
            &[],
            DPI,
            8.0,
        );
        g.moved((300.0, 40.0), true);
        assert_eq!(g.rulers(&[]).len(), 1);
        match g.release(DPI, 8.0) {
            Outcome::Rulers { rulers, added } => {
                assert!(added);
                // Shift kept it level
                assert_eq!(rulers[0], Ruler::new(10.0, 10.0, 300.0, 10.0));
            }
            other => panic!("{other:?}"),
        }
        let mut g = Gestures::default();
        g.press(
            PressMode::Measure(Ruler::new(0.0, 0.0, 0.0, 0.0)),
            (10.0, 10.0),
            &[],
            DPI,
            8.0,
        );
        g.moved((50.0, 10.0), false); // 4 mm: shorter than a ruler can be
        assert_eq!(g.release(DPI, 8.0), Outcome::Nothing);
        assert_eq!(g.chosen, None);
    }

    #[test]
    fn a_ruler_is_chosen_moved_and_reshaped_by_its_ends() {
        let rulers = [Ruler::new(100.0, 100.0, 400.0, 100.0)];
        let mut g = Gestures::default();
        // a click on its band chooses it and starts moving it
        g.press(PressMode::Select, (200.0, 120.0), &rulers, DPI, 8.0);
        assert_eq!(g.chosen, Some(0));
        g.moved((210.0, 130.0), false);
        let Outcome::Rulers {
            rulers: moved,
            added,
        } = g.release(DPI, 8.0)
        else {
            panic!("moved");
        };
        assert!(!added);
        assert_eq!(moved[0], Ruler::new(110.0, 110.0, 410.0, 110.0));
        // its end point is grabbed, not the ruler
        g.press(PressMode::Select, (412.0, 110.0), &moved, DPI, 8.0);
        g.moved((500.0, 110.0), false);
        let Outcome::Rulers { rulers: longer, .. } = g.release(DPI, 8.0) else {
            panic!("reshaped");
        };
        assert_eq!(longer[0], Ruler::new(110.0, 110.0, 500.0, 110.0));
        // a click elsewhere chooses nothing; a click on it without moving changes nothing
        g.press(PressMode::Select, (10.0, 600.0), &longer, DPI, 8.0);
        assert_eq!(g.chosen, None);
        g.press(PressMode::Select, (200.0, 130.0), &longer, DPI, 8.0);
        assert_eq!(g.release(DPI, 8.0), Outcome::Nothing);
        assert_eq!(
            g.delete(&longer),
            Outcome::Rulers {
                rulers: vec![],
                added: false
            }
        );
    }

    #[test]
    fn a_line_shorter_than_two_grabs_is_a_click() {
        let mut g = Gestures::default();
        g.press(PressMode::Line, (0.0, 0.0), &[], DPI, 8.0);
        g.moved((10.0, 0.0), false);
        assert_eq!(g.release(DPI, 8.0), Outcome::Nothing);
        g.press(PressMode::Line, (0.0, 0.0), &[], DPI, 8.0);
        g.moved((100.0, 3.0), false);
        assert!(matches!(g.release(DPI, 8.0), Outcome::Line(_)));
        assert!(g.line.is_some(), "it stays drawn while its menu is open");
    }
}

//! Compare core (model/rulers/process/session, image-free parts) behavior with Python ScanIt.
//! Reads one tagged case per line from stdin, writes one result line per case to stdout.

use std::io::{self, BufRead, Write};

use scanplus_core::{
    ColorMode, Rect, Rotation, Ruler, RulerKind, ScanSettings, Timestamp, Turn, angled_point,
    angled_size, clip_points, dpi_text, estimated_size, flipped_upside_down, normal_angle,
    oriented, stamp_name, stretch, tone_curve, turn_to, turned_left, turned_right, unangled_point,
};

fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn parse<T: std::str::FromStr>(field: &str, name: &str) -> io::Result<T> {
    field
        .parse()
        .map_err(|_| invalid_data(format!("invalid {name}: {field}")))
}

fn num(value: f64) -> String {
    format!("{value:.6}")
}

fn rotation_name(r: Rotation) -> &'static str {
    match r {
        Rotation::None => "none",
        Rotation::Right => "right",
        Rotation::Half => "half",
        Rotation::Left => "left",
    }
}

fn parse_rotation(field: &str) -> io::Result<Rotation> {
    match field {
        "none" => Ok(Rotation::None),
        "right" => Ok(Rotation::Right),
        "half" => Ok(Rotation::Half),
        "left" => Ok(Rotation::Left),
        other => Err(invalid_data(format!("invalid rotation: {other}"))),
    }
}

fn parse_turn(field: &str) -> io::Result<Turn> {
    match field {
        "right" => Ok(Turn::Right),
        "left" => Ok(Turn::Left),
        "flip" => Ok(Turn::Flip),
        "flipdown" => Ok(Turn::FlipDown),
        other => Err(invalid_data(format!("invalid turn: {other}"))),
    }
}

fn parse_kind(field: &str) -> io::Result<RulerKind> {
    match field {
        "plain" => Ok(RulerKind::Plain),
        "override" => Ok(RulerKind::Override),
        "percent" => Ok(RulerKind::Percent),
        other => Err(invalid_data(format!("invalid ruler kind: {other}"))),
    }
}

fn mode_name(mode: ColorMode) -> &'static str {
    match mode {
        ColorMode::Color => "color",
        ColorMode::Gray => "gray",
        ColorMode::BlackWhite => "bw",
    }
}

fn parse_mode(field: &str) -> io::Result<ColorMode> {
    match field {
        "color" => Ok(ColorMode::Color),
        "gray" => Ok(ColorMode::Gray),
        "bw" => Ok(ColorMode::BlackWhite),
        other => Err(invalid_data(format!("invalid color mode: {other}"))),
    }
}

fn parse_rect(field: &str) -> io::Result<Option<Rect>> {
    if field == "-" {
        return Ok(None);
    }
    let parts: Vec<&str> = field.split(',').collect();
    let [x, y, w, h] = parts[..] else {
        return Err(invalid_data(format!("invalid rect: {field}")));
    };
    Ok(Some(Rect::new(
        parse(x, "rect.x")?,
        parse(y, "rect.y")?,
        parse(w, "rect.w")?,
        parse(h, "rect.h")?,
    )))
}

fn rect_str(rect: Option<Rect>) -> String {
    match rect {
        None => "-".to_owned(),
        Some(r) => format!("{},{},{},{}", num(r.x), num(r.y), num(r.w), num(r.h)),
    }
}

fn tuple4(a: i64, b: i64, c: i64, d: i64) -> String {
    format!("({a}, {b}, {c}, {d})")
}

fn run(line: &str) -> io::Result<String> {
    let mut fields = line.split('\t');
    let tag = fields.next().unwrap_or_default();
    let args: Vec<&str> = fields.collect();

    match tag {
        "RECT_PIXELS" => {
            let [x, y, w, h, dpi] = args[..] else {
                return Err(invalid_data("RECT_PIXELS needs 5 fields"));
            };
            let r = Rect::new(
                parse(x, "x")?,
                parse(y, "y")?,
                parse(w, "w")?,
                parse(h, "h")?,
            );
            let (a, b, c, d) = r.to_pixels(parse(dpi, "dpi")?);
            Ok(tuple4(a, b, c, d))
        }
        "RECT_CLAMP" => {
            let [x, y, w, h, bw, bh] = args[..] else {
                return Err(invalid_data("RECT_CLAMP needs 6 fields"));
            };
            let r = Rect::new(
                parse(x, "x")?,
                parse(y, "y")?,
                parse(w, "w")?,
                parse(h, "h")?,
            )
            .clamped(parse(bw, "bw")?, parse(bh, "bh")?);
            Ok(format!(
                "{},{},{},{}",
                num(r.x),
                num(r.y),
                num(r.w),
                num(r.h)
            ))
        }
        "DPI" => {
            let [dpi] = args[..] else {
                return Err(invalid_data("DPI needs 1 field"));
            };
            Ok(dpi_text(parse(dpi, "dpi")?))
        }
        "RULER" => {
            let [x1, y1, x2, y2, scale, kind, dpi, tw, th, turn] = args[..] else {
                return Err(invalid_data("RULER needs 10 fields"));
            };
            let ruler = Ruler {
                x1: parse(x1, "x1")?,
                y1: parse(y1, "y1")?,
                x2: parse(x2, "x2")?,
                y2: parse(y2, "y2")?,
                scale: parse(scale, "scale")?,
                kind: parse_kind(kind)?,
            };
            let dpi: f64 = parse(dpi, "dpi")?;
            let turned = ruler.turned(parse_turn(turn)?, parse(tw, "tw")?, parse(th, "th")?);
            Ok(format!(
                "{}|{}|{}|{},{},{},{}",
                num(ruler.length_mm(dpi)),
                ruler.label(),
                num(ruler.angle()),
                num(turned.x1),
                num(turned.y1),
                num(turned.x2),
                num(turned.y2)
            ))
        }
        "TONE" => {
            let [b, c, g] = args[..] else {
                return Err(invalid_data("TONE needs 3 fields"));
            };
            let lut = tone_curve(parse(b, "b")?, parse(c, "c")?, parse(g, "g")?);
            Ok(join_u8(&lut))
        }
        "CLIP" => {
            let [hist, bp, wp] = args[..] else {
                return Err(invalid_data("CLIP needs 3 fields"));
            };
            let values: Vec<u64> = hist
                .split(',')
                .map(|v| parse(v, "hist"))
                .collect::<io::Result<_>>()?;
            let mut array = [0u64; 256];
            array.copy_from_slice(&values[..256]);
            let (lo, hi) = clip_points(&array, parse(bp, "bp")?, parse(wp, "wp")?);
            Ok(format!("{lo},{hi}|{}", join_u8(&stretch(lo, hi))))
        }
        "STRETCH" => {
            let [lo, hi] = args[..] else {
                return Err(invalid_data("STRETCH needs 2 fields"));
            };
            Ok(join_u8(&stretch(parse(lo, "lo")?, parse(hi, "hi")?)))
        }
        "ANGLE_SIZE" => {
            let [w, h, angle] = args[..] else {
                return Err(invalid_data("ANGLE_SIZE needs 3 fields"));
            };
            let (w, h) = angled_size(parse(w, "w")?, parse(h, "h")?, parse(angle, "angle")?);
            Ok(format!("({w}, {h})"))
        }
        "ANGLE_POINT" => {
            let [x, y, w, h, angle] = args[..] else {
                return Err(invalid_data("ANGLE_POINT needs 5 fields"));
            };
            let (x, y, w, h, angle): (f64, f64, u32, u32, f64) = (
                parse(x, "x")?,
                parse(y, "y")?,
                parse(w, "w")?,
                parse(h, "h")?,
                parse(angle, "angle")?,
            );
            let (apx, apy) = angled_point(x, y, w, h, angle);
            let (upx, upy) = unangled_point(x, y, w, h, angle);
            Ok(format!(
                "{},{}|{},{}",
                num(apx),
                num(apy),
                num(upx),
                num(upy)
            ))
        }
        "NORMAL_ANGLE" => {
            let [angle] = args[..] else {
                return Err(invalid_data("NORMAL_ANGLE needs 1 field"));
            };
            Ok(num(normal_angle(parse(angle, "angle")?)))
        }
        "TURN_TO" => {
            let [line_angle, target] = args[..] else {
                return Err(invalid_data("TURN_TO needs 2 fields"));
            };
            Ok(num(turn_to(
                parse(line_angle, "line_angle")?,
                parse(target, "target")?,
            )))
        }
        "TURNED_RIGHT" => {
            let [rot, mirror] = args[..] else {
                return Err(invalid_data("TURNED_RIGHT needs 2 fields"));
            };
            Ok(rotation_name(turned_right(parse_rotation(rot)?, mirror == "true")).to_owned())
        }
        "TURNED_LEFT" => {
            let [rot, mirror] = args[..] else {
                return Err(invalid_data("TURNED_LEFT needs 2 fields"));
            };
            Ok(rotation_name(turned_left(parse_rotation(rot)?, mirror == "true")).to_owned())
        }
        "FLIPPED" => {
            let [rot, mirror] = args[..] else {
                return Err(invalid_data("FLIPPED needs 2 fields"));
            };
            let (r2, m2) = flipped_upside_down(parse_rotation(rot)?, mirror == "true");
            Ok(format!("{},{}", rotation_name(r2), m2))
        }
        "ORIENTED" => {
            let [turn, rot, mirror] = args[..] else {
                return Err(invalid_data("ORIENTED needs 3 fields"));
            };
            let (r3, m3) = oriented(parse_turn(turn)?, parse_rotation(rot)?, mirror == "true");
            Ok(format!("{},{}", rotation_name(r3), m3))
        }
        "REQUEST" => {
            let [mode, pdpi, sdpi, crop, preview] = args[..] else {
                return Err(invalid_data("REQUEST needs 5 fields"));
            };
            let settings = ScanSettings {
                mode: parse_mode(mode)?,
                preview_dpi: parse(pdpi, "pdpi")?,
                scan_dpi: parse(sdpi, "sdpi")?,
                crop: parse_rect(crop)?,
                ..ScanSettings::default()
            };
            let req = settings.request(preview == "true");
            Ok(format!(
                "{}|{}|{}",
                req.dpi,
                mode_name(req.mode),
                rect_str(req.area)
            ))
        }
        "ESTIMATED" => {
            let [mode, sdpi, crop, bw, bh] = args[..] else {
                return Err(invalid_data("ESTIMATED needs 5 fields"));
            };
            let settings = ScanSettings {
                mode: parse_mode(mode)?,
                scan_dpi: parse(sdpi, "sdpi")?,
                crop: parse_rect(crop)?,
                ..ScanSettings::default()
            };
            let bed = Rect::new(0.0, 0.0, parse(bw, "bw")?, parse(bh, "bh")?);
            let (w, h, size) = estimated_size(&settings, bed);
            Ok(format!("({w}, {h}, {size})"))
        }
        "STAMP" => {
            let [y, mo, d, hh, mm, ss] = args[..] else {
                return Err(invalid_data("STAMP needs 6 fields"));
            };
            Ok(stamp_name(Timestamp {
                year: parse(y, "year")?,
                month: parse(mo, "month")?,
                day: parse(d, "day")?,
                hour: parse(hh, "hour")?,
                minute: parse(mm, "minute")?,
                second: parse(ss, "second")?,
            }))
        }
        other => Err(invalid_data(format!("unknown tag: {other}"))),
    }
}

fn join_u8(values: &[u8]) -> String {
    values
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.is_empty() {
            continue;
        }
        writeln!(out, "{}", run(&line)?)?;
    }
    Ok(())
}

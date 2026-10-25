//! Answer the Canon cases of the Python comparison script, one case per line on stdin.
//! Every number is decimal, every byte string is hex ("-" for none).

use std::io::{self, BufRead, Write};

use scanplus_canon::{
    CanonError, Cmd, activate_data, block_request, check_answer, find_model, identify,
    is_last_block, line_len, make_command, parse_block_header, planar_to_rgb, raw_width,
    read_chunk, scan_param_block, select_source_data,
};

fn main() -> io::Result<()> {
    let mut output = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        writeln!(output, "{}", answer(&line?))?;
    }
    Ok(())
}

fn answer(line: &str) -> String {
    let fields: Vec<&str> = line.split(' ').collect();
    match fields.as_slice() {
        ["make", code, data, answer_len] => match (
            code.parse().ok().and_then(Cmd::from_code),
            unhex(data),
            answer_len.parse(),
        ) {
            (Some(cmd), Some(data), Ok(answer_len)) => match make_command(cmd, &data, answer_len) {
                Ok(packet) => format!("make {}", hex(&packet)),
                Err(error) => format!("make err {}", kind(error)),
            },
            _ => format!("bad {line}"),
        },
        ["answer", data_len, bytes] => match (data_len.parse(), unhex(bytes)) {
            (Ok(data_len), Some(bytes)) => match check_answer(&bytes, data_len) {
                Ok(data) => format!("answer {}", hex(data)),
                Err(error) => format!("answer err {}", kind(error)),
            },
            _ => format!("bad {line}"),
        },
        ["param", xdpi, ydpi, x, y, raw_w, h, color] => match (
            xdpi.parse(),
            ydpi.parse(),
            x.parse(),
            y.parse(),
            raw_w.parse(),
            h.parse(),
            color.parse::<u8>(),
        ) {
            (Ok(xdpi), Ok(ydpi), Ok(x), Ok(y), Ok(raw_w), Ok(h), Ok(color)) => format!(
                "param {}",
                hex(&scan_param_block(xdpi, ydpi, x, y, raw_w, h, color != 0))
            ),
            _ => format!("bad {line}"),
        },
        ["planar", lines, width, bytes] => match (lines.parse(), width.parse(), unhex(bytes)) {
            (Ok(lines), Ok(width), Some(bytes)) => match planar_to_rgb(&bytes, lines, width) {
                Ok(rgb) => format!("planar {}", hex(&rgb)),
                Err(error) => format!("planar err {}", kind(error)),
            },
            _ => format!("bad {line}"),
        },
        ["rawwidth", width] => match width.parse() {
            Ok(width) => match raw_width(width) {
                Ok(raw) => format!("rawwidth {raw}"),
                Err(error) => format!("rawwidth err {}", kind(error)),
            },
            Err(_) => format!("bad {line}"),
        },
        ["linelen", raw_w, color] => match (raw_w.parse(), color.parse::<u8>()) {
            (Ok(raw_w), Ok(color)) => match line_len(raw_w, color != 0) {
                Ok(len) => format!("linelen {len}"),
                Err(error) => format!("linelen err {}", kind(error)),
            },
            _ => format!("bad {line}"),
        },
        ["model", pid] => match pid.parse().ok().and_then(scanplus_canon::find_model) {
            Some(model) => {
                let (bed_w, bed_h) = model.bed_mm();
                let dpis: Vec<String> = model.resolutions().iter().map(u32::to_string).collect();
                format!(
                    "model {}|{}|{}|{}|{}|{}|{:016x},{:016x}",
                    model.name,
                    model.width_75,
                    model.height_75,
                    model.max_dpi,
                    u8::from(model.has_adf),
                    dpis.join(","),
                    bed_w.to_bits(),
                    bed_h.to_bits(),
                )
            }
            None => "model -".to_string(),
        },
        ["maxpx", pid, dpi] => match (pid.parse().ok().and_then(find_model), dpi.parse()) {
            (Some(model), Ok(dpi)) => {
                let (w, h) = model.max_pixels(dpi);
                format!("maxpx {w} {h}")
            }
            (None, Ok(_)) => "maxpx -".to_string(),
            _ => format!("bad {line}"),
        },
        ["identify", vid, pid] => match (vid.parse(), pid.parse()) {
            (Ok(vid), Ok(pid)) => match identify(vid, pid) {
                Some(model) => format!("identify {}", model.name),
                None => "identify -".to_string(),
            },
            _ => format!("bad {line}"),
        },
        ["activate", x] => match x.parse() {
            Ok(x) => packet_line(
                "activate",
                make_command(Cmd::Activate, &activate_data(x), 0),
            ),
            Err(_) => format!("bad {line}"),
        },
        ["select", feeder] => match feeder.parse::<u8>() {
            Ok(feeder) => packet_line(
                "select",
                make_command(Cmd::SelectSource, &select_source_data(feeder != 0), 0),
            ),
            Err(_) => format!("bad {line}"),
        },
        ["blockreq", flag] => match flag.parse() {
            Ok(flag) => format!("blockreq {}", hex(&block_request(flag))),
            Err(_) => format!("bad {line}"),
        },
        ["block", bytes] => match unhex(bytes) {
            Some(bytes) => match parse_block_header(&bytes) {
                Ok((info, size)) => format!("block {info:02x} {size}"),
                Err(error) => format!("block err {}", kind(error)),
            },
            None => format!("bad {line}"),
        },
        ["chunk", left] => match left.parse() {
            Ok(left) => format!("chunk {}", read_chunk(left)),
            Err(_) => format!("bad {line}"),
        },
        ["last", info] => match info.parse() {
            Ok(info) => format!("last {}", u8::from(is_last_block(info))),
            Err(_) => format!("bad {line}"),
        },
        _ => format!("bad {line}"),
    }
}

fn packet_line(name: &str, packet: Result<Vec<u8>, CanonError>) -> String {
    match packet {
        Ok(packet) => format!("{name} {}", hex(&packet)),
        Err(error) => format!("{name} err {}", kind(error)),
    }
}

/// The category of an error, the same words the Python script uses.
fn kind(error: CanonError) -> String {
    match error {
        CanonError::Busy => "busy".to_string(),
        CanonError::Refused(status) => format!("refused {status:04x}"),
        CanonError::Incomplete => "incomplete".to_string(),
        CanonError::Damaged => "damaged".to_string(),
        CanonError::TooLarge => "toolarge".to_string(),
    }
}

/// Bytes as lowercase hex; "-" for no bytes.
fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".to_string();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Hex text back to bytes; "-" is no bytes, None when the text is not hex.
fn unhex(text: &str) -> Option<Vec<u8>> {
    if text == "-" {
        return Some(Vec::new());
    }
    if !text.len().is_multiple_of(2) {
        return None;
    }
    text.as_bytes()
        .chunks(2)
        .map(|pair| {
            std::str::from_utf8(pair)
                .ok()
                .and_then(|digits| u8::from_str_radix(digits, 16).ok())
        })
        .collect()
}

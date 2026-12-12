//! The Canon protocol checked without a scanner. Names follow `tests/test_canon.py`.

use scanplus_canon::{
    CanonError, Cmd, MODELS, activate_data, block_request, check_answer, checksum, find_model,
    identify, is_last_block, line_len, make_command, parse_block_header, planar_to_rgb, raw_width,
    read_chunk, scan_param_block, select_source_data,
};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn command_packet() {
    let cmd = make_command(Cmd::Status, &[], 12).expect("short packet");
    assert_eq!(hex(&cmd), "f3200000000000000c00");

    let cmd = make_command(Cmd::Activate, &[1, 0, 0, 4, 0, 0, 0, 0, 0], 0).expect("short packet");
    assert_eq!(cmd.len(), 20);
    assert_eq!(&cmd[7..9], &[0x00, 0x0a]);
    assert_eq!(cmd[10..].iter().fold(0u8, |s, b| s.wrapping_add(*b)), 0);
}

#[test]
fn answer_check() {
    let data = [1, 0, 0, 0, 3, 0, 0x41, 0, 3, 0, 0];
    let mut good = vec![0x06, 0x06];
    good.extend_from_slice(&data);
    good.push(checksum(&data));
    assert_eq!(check_answer(&good, 12), Ok(&data[..]));

    let mut damaged = good.clone();
    let last = damaged.len() - 1;
    damaged[last] = 0;
    assert_eq!(check_answer(&damaged, 12), Err(CanonError::Damaged));
    assert_eq!(check_answer(&[0x14, 0x14], 0), Err(CanonError::Busy));
}

#[test]
fn scan_param_block_layout() {
    let d = scan_param_block(300, 300, 10, 20, 64, 50, true);
    assert_eq!(d.len() + 1, 0x2E);
    assert_eq!(&d[4..6], &(300u16 | 0x1000).to_be_bytes());
    assert_eq!(u32::from_be_bytes([d[0x10], d[0x11], d[0x12], d[0x13]]), 64);
    assert_eq!(d[0x18], 0x08);
    assert_eq!(d[0x19], 24);
}

#[test]
fn planar_to_rgb_one_line() {
    let raw = [1, 2, 10, 20, 100, 200]; // one line, 2 pixels: RR GG BB
    assert_eq!(planar_to_rgb(&raw, 1, 2), Ok(vec![1, 10, 100, 2, 20, 200]));
}

#[test]
fn planar_to_rgb_short_data_is_an_error() {
    assert_eq!(planar_to_rgb(&[1, 2, 3], 1, 2), Err(CanonError::Incomplete));
    assert_eq!(planar_to_rgb(&[], 0, 5), Ok(Vec::new()));
    assert_eq!(planar_to_rgb(&[1; 9], 3, 0), Ok(Vec::new()));
}

#[test]
fn raw_width_rounds_up_to_32() {
    assert_eq!(raw_width(0), Ok(0));
    assert_eq!(raw_width(1), Ok(32));
    assert_eq!(raw_width(32), Ok(32));
    assert_eq!(raw_width(33), Ok(64));
    assert_eq!(raw_width(u32::MAX), Err(CanonError::TooLarge));
}

#[test]
fn line_len_counts_colour_planes() {
    assert_eq!(line_len(96, false), Ok(96));
    assert_eq!(line_len(96, true), Ok(288));
}

#[test]
fn huge_command_is_refused_not_panicking() {
    assert_eq!(
        make_command(Cmd::Status, &[], 70_000),
        Err(CanonError::TooLarge)
    );
}

#[test]
fn empty_and_one_byte_answers_are_incomplete() {
    assert_eq!(check_answer(&[], 0), Err(CanonError::Incomplete));
    assert_eq!(check_answer(&[0x06], 0), Err(CanonError::Incomplete));
}

#[test]
fn refused_answer_keeps_its_status() {
    assert_eq!(
        check_answer(&[0x15, 0x15], 0),
        Err(CanonError::Refused(0x1515))
    );
}

#[test]
fn block_request_packet() {
    let packet = block_request(4);
    assert_eq!(&packet[..2], &Cmd::ReadImage.code().to_be_bytes());
    assert_eq!(packet[8], 4);
    assert_eq!(packet[10], 0x06);
}

#[test]
fn block_header_is_read() {
    let answer = [0x06, 0x06, 0x28, 0, 0, 0, 0x01, 0x00];
    assert_eq!(parse_block_header(&answer), Ok((0x28, 256)));
    assert!(is_last_block(0x28));
    assert!(!is_last_block(0x00));
}

#[test]
fn short_block_header_is_incomplete() {
    assert_eq!(
        parse_block_header(&[0x06, 0x06, 0, 0]),
        Err(CanonError::Incomplete)
    );
}

#[test]
fn unknown_block_status_is_refused() {
    let answer = [0x12, 0x34, 0, 0, 0, 0, 0, 0];
    assert_eq!(
        parse_block_header(&answer),
        Err(CanonError::Refused(0x1234))
    );
}

#[test]
fn image_data_is_read_in_big_pieces() {
    assert_eq!(scanplus_canon::bulk_read_chunk(100), 100);
    assert_eq!(scanplus_canon::bulk_read_chunk(0x3FF), 0x200);
    assert_eq!(scanplus_canon::bulk_read_chunk(0x8000), 0x8000);
    assert_eq!(scanplus_canon::bulk_read_chunk(1 << 20), 0x10000);
}

#[test]
fn read_chunks_follow_the_rules() {
    assert_eq!(read_chunk(0), 0);
    assert_eq!(read_chunk(100), 100);
    assert_eq!(read_chunk(0x3FF), 0x3FF - 0x1FF);
    assert_eq!(read_chunk(0x1000), 0x1000);
    assert_eq!(read_chunk(10_000), 0x1000);
}

#[test]
fn small_data_blocks() {
    assert_eq!(activate_data(4), [1, 0, 0, 4, 0, 0, 0, 0, 0]);
    assert_eq!(select_source_data(true)[0], 2);
    assert_eq!(select_source_data(false)[0], 1);
}

#[test]
fn models_are_found_by_id() {
    let model = find_model(0x26B4).expect("MF4010 is known");
    assert_eq!(model.name, "Canon MF4010");
    assert!(find_model(0x1234).is_none());
    assert!(identify(0x1234, 0x26B4).is_none());
    assert_eq!(identify(0x04A9, 0x26A3).map(|m| m.has_adf), Some(true));
    assert_eq!(MODELS.len(), 3);
}

#[test]
fn model_bed_and_resolutions() {
    let model = find_model(0x26B4).expect("known");
    assert_eq!(model.resolutions(), vec![75, 100, 150, 200, 300, 600]);
    assert_eq!(model.max_pixels(300), (640 * 300 / 75, 877 * 300 / 75));
    let (w, h) = model.bed_mm();
    assert_eq!(w, 640.0 / 75.0 * 25.4);
    assert_eq!(h, 877.0 / 75.0 * 25.4);
}

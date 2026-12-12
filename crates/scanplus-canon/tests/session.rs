//! The session over a fake port: command bytes, busy repeats, the swallowed first command.

use std::collections::VecDeque;
use std::time::Duration;

use scanplus_canon::{
    Cmd, Port, PortError, Session, SessionError, activate_data, block_request, checksum,
    make_command, scan_param_block, select_source_data,
};

/// A port that records what is written and plays back prepared reads.
#[derive(Default)]
struct Fake {
    written: Vec<Vec<u8>>,
    reads: VecDeque<Result<Vec<u8>, PortError>>,
}

impl Port for Fake {
    fn write(&mut self, data: &[u8], _timeout: Duration) -> Result<(), PortError> {
        self.written.push(data.to_vec());
        Ok(())
    }

    fn read(&mut self, _size: usize, _timeout: Duration) -> Result<Vec<u8>, PortError> {
        self.reads.pop_front().unwrap_or(Err(PortError::Timeout))
    }
}

fn ok() -> Result<Vec<u8>, PortError> {
    Ok(vec![0x06, 0x06])
}

fn ok_with(data: &[u8]) -> Result<Vec<u8>, PortError> {
    let mut answer = vec![0x06, 0x06];
    answer.extend_from_slice(data);
    answer.push(checksum(data));
    Ok(answer)
}

fn status_answer() -> Result<Vec<u8>, PortError> {
    ok_with(&[0; 11])
}

fn block_header(info: u8, size: u16) -> Result<Vec<u8>, PortError> {
    let [high, low] = size.to_be_bytes();
    Ok(vec![0x06, 0x06, info, 0, 0, 0, high, low])
}

fn session(reads: Vec<Result<Vec<u8>, PortError>>) -> Session<Fake> {
    let mut session = Session::new(Fake {
        reads: reads.into(),
        ..Fake::default()
    });
    session.busy_pause = Duration::ZERO;
    session
}

#[test]
fn a_whole_scan_sends_the_commands_in_order() {
    let param = scan_param_block(75, 75, 0, 0, 32, 2, false);
    let mut reads = vec![
        status_answer(), // wake
        ok(),            // activate 0
        ok(),            // activate 4
        ok(),            // start session
        ok(),            // select source
        ok(),            // scan param
        block_header(0, 0),
        block_header(0, 64),
        Ok(vec![7; 64]),
        block_header(0x28, 0),
    ];
    // finish: abort, status, status, activate, status
    reads.extend([
        ok(),
        status_answer(),
        status_answer(),
        ok(),
        status_answer(),
    ]);
    let mut session = session(reads);
    let mut seen = 0;
    let data = session
        .acquire(false, &param, &mut |so_far| seen = so_far.len(), &|| false)
        .expect("scan works");
    assert_eq!(data, vec![7; 64]);
    assert_eq!(seen, 64);
    let port = session.into_port();
    let codes: Vec<u16> = port
        .written
        .iter()
        .map(|p| u16::from_be_bytes([p[0], p[1]]))
        .collect();
    assert_eq!(codes, expected_codes());
    // The bytes are the ones Python sends.
    assert_eq!(
        port.written[1],
        make_command(Cmd::Activate, &activate_data(0), 0).expect("packet")
    );
    assert_eq!(
        port.written[4],
        make_command(Cmd::SelectSource, &select_source_data(false), 0).expect("packet")
    );
    assert_eq!(
        port.written[5],
        make_command(Cmd::ScanParam, &param, 0).expect("packet")
    );
    assert_eq!(port.written[6], block_request(0).to_vec());
    assert_eq!(port.written[7], block_request(4).to_vec());
}

fn expected_codes() -> Vec<u16> {
    // Status, Activate, Activate, StartSession, SelectSource, ScanParam, ReadImage x3
    // (flag 0, flag 4 with data, flag 4 last), then the finish commands.
    [
        Cmd::Status,
        Cmd::Activate,
        Cmd::Activate,
        Cmd::StartSession,
        Cmd::SelectSource,
        Cmd::ScanParam,
        Cmd::ReadImage,
        Cmd::ReadImage,
        Cmd::ReadImage,
        Cmd::AbortSession,
        Cmd::Status,
        Cmd::Status,
        Cmd::Activate,
        Cmd::Status,
    ]
    .map(Cmd::code)
    .to_vec()
}

#[test]
fn busy_is_asked_again() {
    let mut session = session(vec![Ok(vec![0x14, 0x14]), Ok(vec![0x14, 0x14]), ok()]);
    session.start_session().expect("works after busy");
    assert_eq!(session.into_port().written.len(), 3);
}

#[test]
fn a_refusal_is_an_error_with_its_status() {
    let mut session = session(vec![Ok(vec![0x15, 0x15])]);
    let error = session.start_session().expect_err("refused");
    assert_eq!(
        error.to_string(),
        "The scanner refused the command (status 1515)."
    );
}

#[test]
fn the_swallowed_first_command_is_sent_again() {
    let mut session = session(vec![Err(PortError::Timeout), status_answer()]);
    session.wake().expect("second try works");
    assert_eq!(session.into_port().written.len(), 2);
}

#[test]
fn silence_twice_is_a_timeout() {
    let mut session = session(vec![Err(PortError::Timeout), Err(PortError::Timeout)]);
    assert_eq!(session.wake(), Err(SessionError::Timeout));
}

#[test]
fn cancel_keeps_the_blocks_that_came_in() {
    let asked = std::cell::Cell::new(0);
    let mut reads = vec![
        status_answer(),
        ok(),
        ok(),
        ok(),
        ok(),
        ok(),
        block_header(0, 0),
        block_header(0, 32),
        Ok(vec![9; 32]),
    ];
    reads.extend([
        ok(),
        status_answer(),
        status_answer(),
        ok(),
        status_answer(),
    ]);
    let mut session = session(reads);
    let data = session
        .acquire(
            false,
            &scan_param_block(75, 75, 0, 0, 32, 1, false),
            &mut |_| {},
            &|| {
                asked.set(asked.get() + 1);
                asked.get() > 1
            },
        )
        .expect("a stopped scan keeps its data");
    assert_eq!(data, vec![9; 32]);
}

#[test]
fn a_dead_scanner_gives_an_error_not_a_panic() {
    let mut session = session(vec![]);
    assert!(session.acquire(false, &[], &mut |_| {}, &|| false).is_err());
}

#[test]
fn a_scan_that_stops_in_the_middle_is_emptied_and_aborted() {
    // The scanner stops sending in the middle of a block (seen at 300 dpi): the scan fails,
    // what it still sends is thrown away, and the session is aborted with short limits.
    let reads = vec![
        status_answer(),
        ok(),
        ok(),
        ok(),
        ok(),
        ok(),
        block_header(0, 0),
        block_header(0, 4096),
        Err(PortError::Timeout), // the block never comes
        Ok(vec![5; 100]),        // late data, emptied
        Err(PortError::Timeout), // empty now
        ok(),                    // abort
        Err(PortError::Timeout), // nothing more to empty
        status_answer(),         // it answers again
    ];
    let mut session = session(reads);
    let result = session.acquire(
        false,
        &scan_param_block(300, 300, 0, 0, 32, 128, false),
        &mut |_| {},
        &|| false,
    );
    assert_eq!(result, Err(SessionError::Timeout));
    let port = session.into_port();
    let codes: Vec<u16> = port
        .written
        .iter()
        .map(|p| u16::from_be_bytes([p[0], p[1]]))
        .collect();
    let tail = &codes[codes.len() - 2..];
    assert_eq!(
        tail,
        [Cmd::AbortSession.code(), Cmd::Status.code()],
        "abort then status, not the long finish"
    );
    assert!(port.reads.is_empty(), "every prepared read was used");
}

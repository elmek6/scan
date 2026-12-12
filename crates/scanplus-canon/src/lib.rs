//! The Canon imageCLASS (MF4010) scanner protocol: commands, answers, scan parameters and
//! line decoding, over a byte port given from outside, so it is tested without a device.
//! Learnt from the behaviour of SANE pixma_imageclass.c; no code is copied from it.
//! No outside crates.

mod error;
mod model;
mod protocol;
mod scan;
mod session;

pub use error::CanonError;
pub use model::{CANON_VID, MODELS, Model, RESOLUTIONS, find_model, identify};
pub use protocol::{
    BLOCK_REQUEST_LEN, Cmd, HEADER, LAST_BLOCK, SMALL_DATA_LEN, Status, activate_data,
    block_read_chunk, block_request, check_answer, checksum, is_last_block, make_command,
    parse_block_header, read_chunk, select_source_data,
};
pub use scan::{SCAN_PARAM_LEN, line_len, planar_to_rgb, raw_width, scan_param_block};
pub use session::{
    ANSWER_TIMEOUT, BUSY_WAIT, FIRST_TIMEOUT, Port, PortError, Session, SessionError,
};

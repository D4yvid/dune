//! Versioned wire protocol shared by the dune daemon and its clients.

mod command;
mod envelope;
mod error;
mod event;
mod handshake;
pub mod model;
mod reply;
mod stream;
mod wire;

pub use command::{Command, CommandFrame};
pub use envelope::Envelope;
pub use error::{ErrorCode, ErrorData};
pub use event::Event;
pub use handshake::{Hello, Welcome};
pub use model::device::Device;
pub use reply::{Reply, ResultData};
pub use stream::{StreamFrame, decode_stream, encode_stream};
pub use wire::{ClientFrame, WireError, decode_client, encode_envelope, try_encode_envelope};

/// Lowest protocol version this build speaks.
pub const PROTOCOL_MIN: u32 = 1;
/// Highest protocol version this build speaks.
pub const PROTOCOL_MAX: u32 = 1;
/// Envelope version, frozen at 1.
pub const ENVELOPE_VERSION: u32 = 1;

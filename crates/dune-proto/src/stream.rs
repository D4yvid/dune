use crate::wire::WireError;

const STREAM_KIND: u8 = 0x02;
const HEADER_LEN: usize = 9;

/// A binary stream frame: kind byte, stream id, sequence, payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamFrame {
    pub stream: u32,
    pub seq: u32,
    pub payload: Vec<u8>,
}

/// Encodes a frame as `0x02`, stream `u32` BE, seq `u32` BE, payload.
pub fn encode_stream(f: &StreamFrame) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_LEN + f.payload.len());

    out.push(STREAM_KIND);
    out.extend_from_slice(&f.stream.to_be_bytes());
    out.extend_from_slice(&f.seq.to_be_bytes());
    out.extend_from_slice(&f.payload);

    out
}

/// Decodes a binary frame, rejecting a wrong kind byte or a short header.
pub fn decode_stream(bytes: &[u8]) -> Result<StreamFrame, WireError> {
    let (header, payload) = bytes
        .split_first_chunk::<HEADER_LEN>()
        .ok_or(WireError::BadStreamHeader)?;

    let [kind, s0, s1, s2, s3, q0, q1, q2, q3] = *header;

    if kind != STREAM_KIND {
        return Err(WireError::BadStreamHeader);
    }

    Ok(StreamFrame {
        stream: u32::from_be_bytes([s0, s1, s2, s3]),
        seq: u32::from_be_bytes([q0, q1, q2, q3]),
        payload: payload.to_vec(),
    })
}

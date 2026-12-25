#![allow(clippy::unwrap_used, clippy::expect_used)]

use dune_proto::{StreamFrame, decode_client, decode_stream, encode_stream};
use proptest::collection::vec;
use proptest::prelude::*;

proptest! {
    #[test]
    fn decode_client_never_panics(s in ".*") {
        let _ = decode_client(&s);
    }

    #[test]
    fn decode_stream_never_panics(b in vec(any::<u8>(), 0..64)) {
        let _ = decode_stream(&b);
    }

    #[test]
    fn stream_roundtrip(stream: u32, seq: u32, payload in vec(any::<u8>(), 0..256)) {
        let frame = StreamFrame { stream, seq, payload };

        prop_assert_eq!(decode_stream(&encode_stream(&frame)).unwrap(), frame);
    }
}

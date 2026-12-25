use crate::error::StoreError;
use crate::reader::Reader;
use crate::util::{from_db, to_db};
use rusqlite::{Transaction, params};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Items per stored slice.
pub const CHUNK_ITEMS: usize = 50;

/// Every zstd frame starts with this magic number.
const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

const ZSTD_LEVEL: i32 = 3;

type Hash = [u8; 32];

/// SHA-256 of each slice as last written, so unchanged slices are skipped.
///
/// Keep one per session and pass it to every `save_transcript`. If the write
/// fails or the transaction is rolled back, drop it (start from `default()`):
/// it may then claim slices that were never stored.
#[derive(Debug, Clone, Default)]
pub struct SliceHashes {
    hashes: Vec<Hash>,
}

/// Stores the transcript as zstd slices of `CHUNK_ITEMS` items, rewriting only
/// the slices whose uncompressed JSON changed, deleting slices past the end,
/// and recording `last_applied_seq`, all in the caller's transaction.
pub fn save_transcript(
    tx: &Transaction,
    session_id: &str,
    items: &[Value],
    last_applied_seq: u64,
    cache: &mut SliceHashes,
) -> Result<(), StoreError> {
    let mut hashes = Vec::new();

    for (index, slice) in items.chunks(CHUNK_ITEMS).enumerate() {
        let json = serde_json::to_vec(slice)?;
        let hash: Hash = Sha256::digest(&json).into();

        if cache.hashes.get(index) != Some(&hash) {
            write_slice(tx, session_id, index, &json)?;
        }

        hashes.push(hash);
    }

    delete_past(tx, session_id, hashes.len())?;
    set_seq(tx, session_id, last_applied_seq)?;
    cache.hashes = hashes;

    Ok(())
}

fn index_to_db(index: usize) -> Result<i64, StoreError> {
    i64::try_from(index).map_err(|_| StoreError::Overflow)
}

fn write_slice(
    tx: &Transaction,
    session_id: &str,
    index: usize,
    json: &[u8],
) -> Result<(), StoreError> {
    let body = zstd::encode_all(json, ZSTD_LEVEL)?;

    tx.execute(
        "INSERT OR REPLACE INTO session_chunks (session_id, idx, body) VALUES (?1, ?2, ?3)",
        params![session_id, index_to_db(index)?, body],
    )?;

    Ok(())
}

fn delete_past(tx: &Transaction, session_id: &str, count: usize) -> Result<(), StoreError> {
    tx.execute(
        "DELETE FROM session_chunks WHERE session_id = ?1 AND idx >= ?2",
        params![session_id, index_to_db(count)?],
    )?;

    Ok(())
}

fn set_seq(tx: &Transaction, session_id: &str, seq: u64) -> Result<(), StoreError> {
    let changed = tx.execute(
        "UPDATE sessions SET last_applied_seq = ?2 WHERE id = ?1",
        params![session_id, to_db(seq)?],
    )?;

    if changed == 0 {
        return Err(StoreError::NotFound);
    }

    Ok(())
}

/// Loads the transcript items and `last_applied_seq`. A slice that is not a
/// zstd frame is `StoreError::CorruptChunk`; an unknown session is `NotFound`.
pub fn load_transcript(reader: &Reader, session_id: &str) -> Result<(Vec<Value>, u64), StoreError> {
    let seq: i64 = reader
        .query_row(
            "SELECT last_applied_seq FROM sessions WHERE id = ?1",
            params![session_id],
            |row| row.get(0),
        )
        .map_err(|err| match err {
            rusqlite::Error::QueryReturnedNoRows => StoreError::NotFound,
            other => other.into(),
        })?;
    let mut stmt =
        reader.prepare("SELECT body FROM session_chunks WHERE session_id = ?1 ORDER BY idx")?;
    let mut rows = stmt.query(params![session_id])?;
    let mut items = Vec::new();

    while let Some(row) = rows.next()? {
        let body: Vec<u8> = row.get(0)?;

        items.extend(decode_slice(&body)?);
    }

    Ok((items, from_db(seq)?))
}

fn decode_slice(body: &[u8]) -> Result<Vec<Value>, StoreError> {
    if !body.starts_with(&ZSTD_MAGIC) {
        return Err(StoreError::CorruptChunk);
    }

    let json = zstd::decode_all(body).map_err(|_| StoreError::CorruptChunk)?;

    Ok(serde_json::from_slice(&json)?)
}

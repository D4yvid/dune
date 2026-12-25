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
/// Keep one per session and pass it to every `save_transcript`. That function
/// returns the hashes it wrote; replace the cache with them only after the
/// transaction commits, so a rolled-back save never leaves a cache that claims
/// slices that were not stored.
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
    cache: &SliceHashes,
) -> Result<SliceHashes, StoreError> {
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

    Ok(SliceHashes { hashes })
}

/// Writes only `slices` (each `(slice index, its items)`, uncompressed JSON of at most
/// `CHUNK_ITEMS` items), deletes the slices from `slice_count` on, and records `last_applied_seq`,
/// all in the caller's transaction. The caller tracks which slices changed, so unchanged ones are
/// neither serialized nor hashed.
pub fn save_slices(
    tx: &Transaction,
    session_id: &str,
    slices: &[(usize, Vec<Value>)],
    slice_count: usize,
    last_applied_seq: u64,
) -> Result<(), StoreError> {
    for (index, items) in slices {
        write_slice(tx, session_id, *index, &serde_json::to_vec(items)?)?;
    }

    delete_past(tx, session_id, slice_count)?;
    set_seq(tx, session_id, last_applied_seq)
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

/// Loads the transcript items and `last_applied_seq` from one snapshot. A
/// slice that is not a zstd frame is `StoreError::CorruptChunk`; an unknown
/// session is `NotFound`.
pub fn load_transcript(reader: &Reader, session_id: &str) -> Result<(Vec<Value>, u64), StoreError> {
    load_with(reader, session_id, || {})
}

/// `load_transcript` with a hook that runs after the snapshot is taken and
/// before the slices are read, so tests can commit a write in between.
fn load_with(
    reader: &Reader,
    session_id: &str,
    between: impl FnOnce(),
) -> Result<(Vec<Value>, u64), StoreError> {
    let tx = reader.unchecked_transaction()?;
    let seq: i64 = tx
        .query_row(
            "SELECT last_applied_seq FROM sessions WHERE id = ?1",
            params![session_id],
            |row| row.get(0),
        )
        .map_err(|err| match err {
            rusqlite::Error::QueryReturnedNoRows => StoreError::NotFound,
            other => other.into(),
        })?;

    between();

    let mut stmt =
        tx.prepare("SELECT body FROM session_chunks WHERE session_id = ?1 ORDER BY idx")?;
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use crate::Store;
    use rusqlite::Connection;
    use serde_json::json;

    #[test]
    fn seq_and_items_come_from_one_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dune.db");
        let store = Store::open(&path).unwrap();
        let mut writer = Connection::open(&path).unwrap();

        writer
            .execute_batch(
                "PRAGMA foreign_keys = ON;
                 INSERT INTO engine_profiles VALUES ('pr', 'n', 'claude', 'a', NULL, NULL, 1);
                 INSERT INTO sessions (id, project_id, profile_id, title, state, error, acp_session_id, resume_token, holder_socket, last_applied_seq, created_at, updated_at, connected_at) VALUES ('s', NULL, 'pr', 't', 'idle', NULL, NULL, NULL, NULL, 0, 1, 1, 0);",
            )
            .unwrap();

        let save = |conn: &mut Connection, count: usize, seq: u64| {
            let tx = conn.transaction().unwrap();
            let items: Vec<Value> = (0..count).map(|i| json!({ "n": i })).collect();

            save_transcript(&tx, "s", &items, seq, &SliceHashes::default()).unwrap();
            tx.commit().unwrap();
        };

        save(&mut writer, 3, 10);

        let reader = store.reader().unwrap();
        let (items, seq) = load_with(&reader, "s", || save(&mut writer, 5, 20)).unwrap();

        assert_eq!((items.len(), seq), (3, 10));

        let (items, seq) = load_transcript(&reader, "s").unwrap();

        assert_eq!((items.len(), seq), (5, 20));
    }
}

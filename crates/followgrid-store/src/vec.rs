//! Optional vector index, available only when the `sqlite-vec` extension is loaded.
//!
//! The store never loads the extension itself (that needs `unsafe` and a native
//! binary). A host that ships it registers it before opening the store; the store
//! then detects it and creates the table. Without it, [`try_enable`] returns `false`
//! and everything else works unchanged.
//!
//! Chunk ids must start with `<meeting id>:`; erasing a meeting deletes its rows by
//! that prefix.

use rusqlite::Connection;

/// Embedding dimensions of the local model.
pub const EMBEDDING_DIMENSIONS: usize = 384;

const CREATE_VEC_TABLE: &str = "CREATE VIRTUAL TABLE IF NOT EXISTS search_vec USING vec0(
    chunk_id TEXT PRIMARY KEY,
    embedding FLOAT[384] distance_metric=cosine
)";

/// Creates the vector table when the extension is present. Returns `false`
/// (without error) when it is not loaded or the table cannot be created.
pub fn try_enable(conn: &Connection) -> bool {
    let loaded = conn
        .query_row("SELECT vec_version()", [], |row| row.get::<_, String>(0))
        .is_ok();
    loaded && conn.execute_batch(CREATE_VEC_TABLE).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_without_extension() {
        let conn = Connection::open_in_memory().unwrap();
        assert!(!try_enable(&conn));
    }
}

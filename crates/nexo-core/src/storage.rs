use nexo_crypto::KdfParams;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use thiserror::Error;

use crate::model::TrustedPeer;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
pub struct VaultMeta {
    pub vault_id: String,
    pub salt: Vec<u8>,
    pub kdf_params: KdfParams,
    pub key_check: Vec<u8>,
}

/// Atomic SQLite WAL storage for encrypted CRDT snapshots and incremental oplog.
pub struct VaultStorage {
    conn: Connection,
}

impl VaultStorage {
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        // WAL + FULL synchronous guarantees zero data loss on crash/power loss.
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = FULL;
            PRAGMA secure_delete = ON;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS vault_meta (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                vault_id TEXT NOT NULL,
                salt BLOB NOT NULL,
                kdf_json TEXT NOT NULL,
                key_check BLOB NOT NULL
            );

            CREATE TABLE IF NOT EXISTS vault_snapshot (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                payload BLOB NOT NULL,
                updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS vault_oplog (
                seq INTEGER PRIMARY KEY AUTOINCREMENT,
                payload BLOB NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS trusted_peers (
                node_id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                endpoint_addr_json TEXT NOT NULL DEFAULT '',
                added_at INTEGER NOT NULL,
                last_sync_at INTEGER
            );
            ",
        )?;
        // Lightweight schema migration for existing vaults created before endpoint_addr_json existed
        let _ = conn.execute(
            "ALTER TABLE trusted_peers ADD COLUMN endpoint_addr_json TEXT NOT NULL DEFAULT ''",
            [],
        );
        // Clean up any legacy duplicate peer rows sharing the same device name,
        // keeping the most recently synced (or most recently added) entry per device.
        let _ = conn.execute(
            "DELETE FROM trusted_peers
             WHERE TRIM(name) != ''
               AND node_id NOT IN (
                 SELECT node_id FROM (
                   SELECT node_id,
                          ROW_NUMBER() OVER (
                            PARTITION BY LOWER(TRIM(name))
                            ORDER BY COALESCE(last_sync_at, 0) DESC, added_at DESC, node_id DESC
                          ) AS rn
                   FROM trusted_peers
                   WHERE TRIM(name) != ''
                 )
                 WHERE rn = 1
               )",
            [],
        );
        Ok(Self { conn })
    }

    pub fn is_initialized(&self) -> Result<bool, StorageError> {
        let count: i64 =
            self.conn
                .query_row("SELECT COUNT(*) FROM vault_meta WHERE id = 1", [], |r| {
                    r.get(0)
                })?;
        Ok(count > 0)
    }

    pub fn save_meta(&self, meta: &VaultMeta) -> Result<(), StorageError> {
        let kdf_json = serde_json::to_string(&meta.kdf_params)?;
        self.conn.execute(
            "INSERT OR REPLACE INTO vault_meta (id, vault_id, salt, kdf_json, key_check)
             VALUES (1, ?1, ?2, ?3, ?4)",
            params![meta.vault_id, meta.salt, kdf_json, meta.key_check],
        )?;
        Ok(())
    }

    pub fn load_meta(&self) -> Result<Option<VaultMeta>, StorageError> {
        let row = self
            .conn
            .query_row(
                "SELECT vault_id, salt, kdf_json, key_check FROM vault_meta WHERE id = 1",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Vec<u8>>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Vec<u8>>(3)?,
                    ))
                },
            )
            .optional()?;

        match row {
            Some((vault_id, salt, kdf_json, key_check)) => {
                let kdf_params: KdfParams = serde_json::from_str(&kdf_json)?;
                Ok(Some(VaultMeta {
                    vault_id,
                    salt,
                    kdf_params,
                    key_check,
                }))
            }
            None => Ok(None),
        }
    }

    pub fn load_snapshot(&self) -> Result<Option<Vec<u8>>, StorageError> {
        self.conn
            .query_row(
                "SELECT payload FROM vault_snapshot WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn load_oplog(&self) -> Result<Vec<Vec<u8>>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT payload FROM vault_oplog ORDER BY seq ASC")?;
        let rows = stmt.query_map([], |r| r.get::<_, Vec<u8>>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn append_oplog(&self, encrypted_update: &[u8], now_ms: i64) -> Result<i64, StorageError> {
        self.conn.execute(
            "INSERT INTO vault_oplog (payload, created_at) VALUES (?1, ?2)",
            params![encrypted_update, now_ms],
        )?;
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM vault_oplog", [], |r| r.get(0))?;
        Ok(count)
    }

    /// Atomically replace snapshot and clear oplog inside a single SQLite transaction.
    pub fn compact_snapshot(
        &mut self,
        encrypted_snapshot: &[u8],
        now_ms: i64,
    ) -> Result<(), StorageError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO vault_snapshot (id, payload, updated_at) VALUES (1, ?1, ?2)",
            params![encrypted_snapshot, now_ms],
        )?;
        tx.execute("DELETE FROM vault_oplog", [])?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_peers(&self) -> Result<Vec<TrustedPeer>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT node_id, name, endpoint_addr_json, added_at, last_sync_at FROM trusted_peers ORDER BY added_at DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(TrustedPeer {
                node_id: r.get(0)?,
                name: r.get(1)?,
                endpoint_addr_json: r.get(2)?,
                added_at: r.get(3)?,
                last_sync_at: r.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn upsert_peer(&self, peer: &TrustedPeer) -> Result<(), StorageError> {
        let trimmed_name = peer.name.trim();
        if !trimmed_name.is_empty() {
            // If the same physical device reconnected with a regenerated node_id,
            // replace its stale record instead of duplicating it in trusted_peers.
            self.conn.execute(
                "DELETE FROM trusted_peers
                 WHERE LOWER(TRIM(name)) = LOWER(?1) AND node_id != ?2",
                params![trimmed_name, peer.node_id],
            )?;
        }
        self.conn.execute(
            "INSERT INTO trusted_peers (node_id, name, endpoint_addr_json, added_at, last_sync_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(node_id) DO UPDATE SET
               name = excluded.name,
               endpoint_addr_json = CASE
                 WHEN excluded.endpoint_addr_json != '' THEN excluded.endpoint_addr_json
                 ELSE trusted_peers.endpoint_addr_json
               END,
               last_sync_at = COALESCE(excluded.last_sync_at, trusted_peers.last_sync_at)",
            params![
                peer.node_id,
                peer.name,
                peer.endpoint_addr_json,
                peer.added_at,
                peer.last_sync_at
            ],
        )?;
        Ok(())
    }

    pub fn touch_peer_sync(&self, node_id: &str, now_ms: i64) -> Result<(), StorageError> {
        self.conn.execute(
            "UPDATE trusted_peers SET last_sync_at = ?2 WHERE node_id = ?1",
            params![node_id, now_ms],
        )?;
        Ok(())
    }

    pub fn remove_peer(&self, node_id: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "DELETE FROM trusted_peers WHERE node_id = ?1",
            params![node_id],
        )?;
        Ok(())
    }
}

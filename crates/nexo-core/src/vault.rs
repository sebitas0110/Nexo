use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use nexo_crypto::{generate_salt, CryptoError, KdfParams, VaultKey};
use loro::{ExportMode, LoroDoc, LoroValue, VersionVector};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::model::{NewEntry, TrustedPeer, UpdateEntry, VaultEntry};
use crate::storage::{StorageError, VaultMeta, VaultStorage};

const KEY_CHECK_MAGIC: &[u8] = b"NEXO_VAULT_OK_V1";
const AAD_KEY_CHECK: &[u8] = b"nexo:key_check:v1";
const AAD_SNAPSHOT: &[u8] = b"nexo:snapshot:v1";
const AAD_OPLOG: &[u8] = b"nexo:oplog:v1";
const AAD_WIRE_SYNC: &[u8] = b"nexo:wire_sync:v1";
const COMPACT_EVERY_N_OPS: i64 = 25;

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("crypto error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("crdt error: {0}")]
    Crdt(String),
    #[error("vault is already initialized")]
    AlreadyInitialized,
    #[error("vault is not initialized")]
    NotInitialized,
    #[error("entry not found: {0}")]
    EntryNotFound(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultSummary {
    pub vault_id: String,
    pub entry_count: usize,
    pub peer_count: usize,
}

pub struct Vault {
    storage: VaultStorage,
    meta: VaultMeta,
    key: VaultKey,
    doc: LoroDoc,
}

impl Vault {
    pub fn is_initialized(path: &Path) -> Result<bool, VaultError> {
        let storage = VaultStorage::open(path)?;
        Ok(storage.is_initialized()?)
    }

    /// Create a brand-new encrypted CRDT vault on disk.
    pub fn create(
        path: &Path,
        master_password: &str,
        kdf_params: KdfParams,
    ) -> Result<Self, VaultError> {
        let mut storage = VaultStorage::open(path)?;
        if storage.is_initialized()? {
            return Err(VaultError::AlreadyInitialized);
        }

        let salt = generate_salt().to_vec();
        let key = VaultKey::derive(master_password.as_bytes(), &salt, kdf_params)?;
        let key_check = key.encrypt(KEY_CHECK_MAGIC, AAD_KEY_CHECK)?;
        let vault_id = Uuid::new_v4().to_string();

        let meta = VaultMeta {
            vault_id,
            salt,
            kdf_params,
            key_check,
        };
        storage.save_meta(&meta)?;

        let doc = LoroDoc::new();
        let snapshot = doc
            .export(ExportMode::Snapshot)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        let encrypted_snapshot = key.encrypt(&snapshot, AAD_SNAPSHOT)?;
        storage.compact_snapshot(&encrypted_snapshot, now_ms())?;

        Ok(Self {
            storage,
            meta,
            key,
            doc,
        })
    }

    /// Unlock an existing vault from disk, verifying the master password and replaying WAL oplog.
    pub fn unlock(path: &Path, master_password: &str) -> Result<Self, VaultError> {
        let storage = VaultStorage::open(path)?;
        let meta = storage.load_meta()?.ok_or(VaultError::NotInitialized)?;
        let key = VaultKey::derive(master_password.as_bytes(), &meta.salt, meta.kdf_params)?;

        let check = key.decrypt(&meta.key_check, AAD_KEY_CHECK)?;
        if check.as_slice() != KEY_CHECK_MAGIC {
            return Err(VaultError::Crypto(CryptoError::DecryptionFailed));
        }

        let doc = LoroDoc::new();
        if let Some(enc_snap) = storage.load_snapshot()? {
            let snap = key.decrypt(&enc_snap, AAD_SNAPSHOT)?;
            doc.import(&snap)
                .map_err(|e| VaultError::Crdt(e.to_string()))?;
        }
        for enc_op in storage.load_oplog()? {
            let op = key.decrypt(&enc_op, AAD_OPLOG)?;
            doc.import(&op)
                .map_err(|e| VaultError::Crdt(e.to_string()))?;
        }

        Ok(Self {
            storage,
            meta,
            key,
            doc,
        })
    }

    /// Initialize a local vault directly from a synced vault metadata + encrypted snapshot (first-time pairing).
    pub fn create_from_remote(
        path: &Path,
        vault_id: String,
        salt: Vec<u8>,
        kdf_params: KdfParams,
        master_password: &str,
        encrypted_snapshot: &[u8],
    ) -> Result<Self, VaultError> {
        let mut storage = VaultStorage::open(path)?;
        let key = VaultKey::derive(master_password.as_bytes(), &salt, kdf_params)?;
        let plain_snap = key.decrypt(encrypted_snapshot, AAD_WIRE_SYNC)?;

        let doc = LoroDoc::new();
        doc.import(&plain_snap)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;

        let key_check = key.encrypt(KEY_CHECK_MAGIC, AAD_KEY_CHECK)?;
        let meta = VaultMeta {
            vault_id,
            salt,
            kdf_params,
            key_check,
        };
        storage.save_meta(&meta)?;

        let local_enc_snap = key.encrypt(&plain_snap, AAD_SNAPSHOT)?;
        storage.compact_snapshot(&local_enc_snap, now_ms())?;

        Ok(Self {
            storage,
            meta,
            key,
            doc,
        })
    }

    pub fn vault_id(&self) -> &str {
        &self.meta.vault_id
    }

    pub fn meta(&self) -> &VaultMeta {
        &self.meta
    }

    pub fn summary(&self) -> Result<VaultSummary, VaultError> {
        let entries = self.list_entries()?;
        let peers = self.storage.list_peers()?;
        Ok(VaultSummary {
            vault_id: self.meta.vault_id.clone(),
            entry_count: entries.len(),
            peer_count: peers.len(),
        })
    }

    /// List all non-deleted entries, sorted by favorite desc then title asc.
    pub fn list_entries(&self) -> Result<Vec<VaultEntry>, VaultError> {
        let entries_map = self.doc.get_map("entries");
        let deep = entries_map.get_deep_value();
        let mut result = Vec::new();

        if let LoroValue::Map(map) = deep {
            for (id, val) in map.iter() {
                if let Some(entry) = decode_entry(id, val) {
                    if !entry.deleted {
                        result.push(entry);
                    }
                }
            }
        }

        result.sort_by(|a, b| {
            b.favorite
                .cmp(&a.favorite)
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        Ok(result)
    }

    pub fn create_entry(&mut self, input: NewEntry) -> Result<VaultEntry, VaultError> {
        let now = now_ms();
        let entry = VaultEntry {
            id: Uuid::new_v4().to_string(),
            title: input.title,
            url: input.url,
            username: input.username,
            password: input.password,
            notes: input.notes,
            tags: input.tags,
            favorite: input.favorite,
            created_at: now,
            updated_at: now,
            deleted: false,
        };

        let before = self.doc.oplog_vv();
        self.write_entry_to_crdt(&entry)?;
        self.persist_delta_since(&before)?;
        Ok(entry)
    }

    pub fn update_entry(&mut self, input: UpdateEntry) -> Result<VaultEntry, VaultError> {
        let existing = self
            .get_entry(&input.id)?
            .ok_or_else(|| VaultError::EntryNotFound(input.id.clone()))?;

        let updated = VaultEntry {
            id: existing.id,
            title: input.title,
            url: input.url,
            username: input.username,
            password: input.password,
            notes: input.notes,
            tags: input.tags,
            favorite: input.favorite,
            created_at: existing.created_at,
            updated_at: now_ms(),
            deleted: false,
        };

        let before = self.doc.oplog_vv();
        self.write_entry_to_crdt(&updated)?;
        self.persist_delta_since(&before)?;
        Ok(updated)
    }

    /// Soft-delete (tombstone) so deletions propagate cleanly across P2P devices.
    pub fn delete_entry(&mut self, id: &str) -> Result<(), VaultError> {
        let entries_map = self.doc.get_map("entries");
        let entry_map = entries_map
            .ensure_mergeable_map(id)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;

        let before = self.doc.oplog_vv();
        entry_map
            .insert("deleted", true)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        entry_map
            .insert("updated_at", now_ms())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        self.doc.commit();
        self.persist_delta_since(&before)?;
        Ok(())
    }

    pub fn get_entry(&self, id: &str) -> Result<Option<VaultEntry>, VaultError> {
        let entries_map = self.doc.get_map("entries");
        let deep = entries_map.get_deep_value();
        if let LoroValue::Map(map) = deep {
            if let Some(val) = map.get(id) {
                return Ok(decode_entry(id, val));
            }
        }
        Ok(None)
    }

    // --- P2P Sync Helpers (Encrypted CRDT Wire Format) ---

    /// Export our current CRDT VersionVector (unencrypted metadata: peer IDs + counters only).
    pub fn export_version_vector(&self) -> Vec<u8> {
        self.doc.oplog_vv().encode()
    }

    /// Export only the encrypted CRDT deltas missing from `remote_vv_bytes`.
    /// If `remote_vv_bytes` is empty, exports a full encrypted snapshot.
    pub fn export_encrypted_sync_payload(&self, remote_vv_bytes: &[u8]) -> Result<Vec<u8>, VaultError> {
        let plain = if remote_vv_bytes.is_empty() {
            self.doc
                .export(ExportMode::Snapshot)
                .map_err(|e| VaultError::Crdt(e.to_string()))?
        } else {
            let vv = VersionVector::decode(remote_vv_bytes)
                .map_err(|e| VaultError::Crdt(e.to_string()))?;
            self.doc
                .export(ExportMode::updates(&vv))
                .map_err(|e| VaultError::Crdt(e.to_string()))?
        };
        Ok(self.key.encrypt(&plain, AAD_WIRE_SYNC)?)
    }

    /// Decrypt and merge incoming P2P CRDT deltas/snapshot, persisting atomically to SQLite WAL.
    pub fn import_encrypted_sync_payload(&mut self, encrypted: &[u8]) -> Result<(), VaultError> {
        if encrypted.is_empty() {
            return Ok(());
        }
        let plain = self.key.decrypt(encrypted, AAD_WIRE_SYNC)?;
        if plain.is_empty() {
            return Ok(());
        }
        let before = self.doc.oplog_vv();
        self.doc
            .import(&plain)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        self.persist_delta_since(&before)?;
        Ok(())
    }

    // --- Trusted Peer Management ---

    pub fn list_peers(&self) -> Result<Vec<TrustedPeer>, VaultError> {
        Ok(self.storage.list_peers()?)
    }

    pub fn add_or_update_peer(
        &self,
        node_id: String,
        name: String,
        endpoint_addr_json: String,
    ) -> Result<TrustedPeer, VaultError> {
        let peer = TrustedPeer {
            node_id,
            name,
            endpoint_addr_json,
            added_at: now_ms(),
            last_sync_at: None,
        };
        self.storage.upsert_peer(&peer)?;
        Ok(peer)
    }

    pub fn mark_peer_synced(&self, node_id: &str) -> Result<(), VaultError> {
        self.storage.touch_peer_sync(node_id, now_ms())?;
        Ok(())
    }

    pub fn remove_peer(&self, node_id: &str) -> Result<(), VaultError> {
        self.storage.remove_peer(node_id)?;
        Ok(())
    }

    // --- Internal ---

    fn write_entry_to_crdt(&self, entry: &VaultEntry) -> Result<(), VaultError> {
        let entries_map = self.doc.get_map("entries");
        let entry_map = entries_map
            .ensure_mergeable_map(&entry.id)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;

        let tags_json = serde_json::to_string(&entry.tags).unwrap_or_else(|_| "[]".to_string());

        entry_map
            .insert("title", entry.title.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        entry_map
            .insert("url", entry.url.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        entry_map
            .insert("username", entry.username.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        entry_map
            .insert("password", entry.password.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        entry_map
            .insert("notes", entry.notes.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        entry_map
            .insert("tags", tags_json.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        entry_map
            .insert("favorite", entry.favorite)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        entry_map
            .insert("created_at", entry.created_at)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        entry_map
            .insert("updated_at", entry.updated_at)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        entry_map
            .insert("deleted", entry.deleted)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;

        self.doc.commit();
        Ok(())
    }

    fn persist_delta_since(&mut self, before: &VersionVector) -> Result<(), VaultError> {
        let delta = self
            .doc
            .export(ExportMode::updates(before))
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        if delta.is_empty() {
            return Ok(());
        }
        let enc_delta = self.key.encrypt(&delta, AAD_OPLOG)?;
        let oplog_count = self.storage.append_oplog(&enc_delta, now_ms())?;

        if oplog_count >= COMPACT_EVERY_N_OPS {
            let snap = self
                .doc
                .export(ExportMode::Snapshot)
                .map_err(|e| VaultError::Crdt(e.to_string()))?;
            let enc_snap = self.key.encrypt(&snap, AAD_SNAPSHOT)?;
            self.storage.compact_snapshot(&enc_snap, now_ms())?;
        }
        Ok(())
    }
}

fn decode_entry(id: &str, val: &LoroValue) -> Option<VaultEntry> {
    let LoroValue::Map(map) = val else {
        return None;
    };

    let get_str = |k: &str| -> String {
        match map.get(k) {
            Some(LoroValue::String(s)) => s.as_str().to_string(),
            _ => String::new(),
        }
    };
    let get_i64 = |k: &str| -> i64 {
        match map.get(k) {
            Some(LoroValue::I64(n)) => *n,
            _ => 0,
        }
    };
    let get_bool = |k: &str| -> bool {
        match map.get(k) {
            Some(LoroValue::Bool(b)) => *b,
            _ => false,
        }
    };

    let tags_raw = get_str("tags");
    let tags: Vec<String> = serde_json::from_str(&tags_raw).unwrap_or_default();

    Some(VaultEntry {
        id: id.to_string(),
        title: get_str("title"),
        url: get_str("url"),
        username: get_str("username"),
        password: get_str("password"),
        notes: get_str("notes"),
        tags,
        favorite: get_bool("favorite"),
        created_at: get_i64("created_at"),
        updated_at: get_i64("updated_at"),
        deleted: get_bool("deleted"),
    })
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn temp_vault_path(name: &str) -> std::path::PathBuf {
        let p = env::temp_dir().join(format!("nexo_test_{}_{}.db", name, Uuid::new_v4()));
        let _ = std::fs::remove_file(&p);
        p
    }

    #[test]
    fn offline_edits_merge_without_data_loss() {
        let p_pc = temp_vault_path("pc");
        let p_mobile = temp_vault_path("mobile");

        // 1. Create vault on PC and add GitHub entry
        let mut pc = Vault::create(&p_pc, "master-pass-123", KdfParams::fast_for_test()).unwrap();
        let gh = pc
            .create_entry(NewEntry {
                title: "GitHub".into(),
                url: "https://github.com".into(),
                username: "dev@example.com".into(),
                password: "old-password".into(),
                notes: "2FA enabled".into(),
                tags: vec!["dev".into()],
                favorite: true,
            })
            .unwrap();

        // 2. Pair Mobile from PC encrypted snapshot
        let snap = pc.export_encrypted_sync_payload(&[]).unwrap();
        let meta = pc.meta().clone();
        let mut mobile = Vault::create_from_remote(
            &p_mobile,
            meta.vault_id,
            meta.salt,
            meta.kdf_params,
            "master-pass-123",
            &snap,
        )
        .unwrap();

        // 3. Offline concurrent edits:
        //    PC adds Gmail; Mobile adds Spotify & updates GitHub password
        pc.create_entry(NewEntry {
            title: "Gmail".into(),
            url: "https://mail.google.com".into(),
            username: "me@gmail.com".into(),
            password: "gmail-pass".into(),
            notes: "".into(),
            tags: vec![],
            favorite: false,
        })
        .unwrap();

        mobile
            .create_entry(NewEntry {
                title: "Spotify".into(),
                url: "https://spotify.com".into(),
                username: "me@gmail.com".into(),
                password: "spotify-pass".into(),
                notes: "".into(),
                tags: vec![],
                favorite: false,
            })
            .unwrap();

        mobile
            .update_entry(UpdateEntry {
                id: gh.id.clone(),
                title: "GitHub".into(),
                url: "https://github.com".into(),
                username: "dev@example.com".into(),
                password: "new-rotated-password".into(),
                notes: "2FA enabled".into(),
                tags: vec!["dev".into()],
                favorite: true,
            })
            .unwrap();

        // 4. Exchange only deltas via VersionVectors
        let pc_vv = pc.export_version_vector();
        let mobile_vv = mobile.export_version_vector();

        let delta_for_mobile = pc.export_encrypted_sync_payload(&mobile_vv).unwrap();
        let delta_for_pc = mobile.export_encrypted_sync_payload(&pc_vv).unwrap();

        pc.import_encrypted_sync_payload(&delta_for_pc).unwrap();
        mobile.import_encrypted_sync_payload(&delta_for_mobile).unwrap();

        // 5. Both devices have all 3 entries and the updated GitHub password!
        let pc_entries = pc.list_entries().unwrap();
        let mobile_entries = mobile.list_entries().unwrap();
        assert_eq!(pc_entries.len(), 3);
        assert_eq!(mobile_entries.len(), 3);
        assert_eq!(
            pc.get_entry(&gh.id).unwrap().unwrap().password,
            "new-rotated-password"
        );
        assert_eq!(
            mobile.get_entry(&gh.id).unwrap().unwrap().password,
            "new-rotated-password"
        );

        let _ = std::fs::remove_file(&p_pc);
        let _ = std::fs::remove_file(&p_mobile);
    }

    #[test]
    fn reconnecting_same_device_deduplicates_peers() {
        let p = temp_vault_path("dedup_peers");
        let vault = Vault::create(&p, "master-pass-123", KdfParams::fast_for_test()).unwrap();

        vault
            .add_or_update_peer("node-old-1".into(), "Android".into(), "{}".into())
            .unwrap();
        vault.mark_peer_synced("node-old-1").unwrap();
        assert_eq!(vault.list_peers().unwrap().len(), 1);

        // Same device reconnects with a new node_id
        vault
            .add_or_update_peer("node-new-2".into(), "android ".into(), "{\"new\":true}".into())
            .unwrap();
        let peers = vault.list_peers().unwrap();
        assert_eq!(peers.len(), 1);
        assert_eq!(peers[0].node_id, "node-new-2");

        // Another distinct device stays separate
        vault
            .add_or_update_peer("node-pc-3".into(), "Mi Laptop".into(), "{}".into())
            .unwrap();
        assert_eq!(vault.list_peers().unwrap().len(), 2);

        let _ = std::fs::remove_file(&p);
    }
}

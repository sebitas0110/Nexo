use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use nexo_crypto::{blake3_hex, generate_salt, CryptoError, KdfParams, VaultKey};
use loro::{ExportMode, LoroDoc, LoroValue, VersionVector};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::model::{
    DriveCloudConfig, NewEntry, TrustedPeer, UpdateEntry, UpdateFileMeta, VaultEntry, VaultFile,
};
use crate::storage::{StorageError, VaultMeta, VaultStorage};

const KEY_CHECK_MAGIC: &[u8] = b"NEXO_VAULT_OK_V1";
const AAD_KEY_CHECK: &[u8] = b"nexo:key_check:v1";
const AAD_SNAPSHOT: &[u8] = b"nexo:snapshot:v1";
const AAD_OPLOG: &[u8] = b"nexo:oplog:v1";
const AAD_WIRE_SYNC: &[u8] = b"nexo:wire_sync:v1";
const AAD_BLOB_PREFIX: &[u8] = b"nexo:blob:v1:";
const COMPACT_EVERY_N_OPS: i64 = 25;

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("crypto error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("crdt error: {0}")]
    Crdt(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("vault is already initialized")]
    AlreadyInitialized,
    #[error("vault is not initialized")]
    NotInitialized,
    #[error("entry not found: {0}")]
    EntryNotFound(String),
    #[error("file not found: {0}")]
    FileNotFound(String),
    #[error("encrypted blob not cached locally yet: {0}")]
    BlobMissing(String),
    #[error("invalid blob hash")]
    InvalidBlobHash,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultSummary {
    pub vault_id: String,
    pub entry_count: usize,
    pub file_count: usize,
    pub peer_count: usize,
}

pub struct Vault {
    storage: VaultStorage,
    blobs_dir: PathBuf,
    meta: VaultMeta,
    key: VaultKey,
    doc: LoroDoc,
}

fn resolve_blobs_dir(vault_path: &Path) -> PathBuf {
    vault_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("blobs")
}

fn is_valid_blob_hash(hash: &str) -> bool {
    !hash.is_empty() && hash.len() <= 128 && hash.bytes().all(|b| b.is_ascii_hexdigit())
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

        let blobs_dir = resolve_blobs_dir(path);
        let _ = std::fs::create_dir_all(&blobs_dir);

        Ok(Self {
            storage,
            blobs_dir,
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

        let blobs_dir = resolve_blobs_dir(path);
        let _ = std::fs::create_dir_all(&blobs_dir);

        Ok(Self {
            storage,
            blobs_dir,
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

        let blobs_dir = resolve_blobs_dir(path);
        let _ = std::fs::create_dir_all(&blobs_dir);

        Ok(Self {
            storage,
            blobs_dir,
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
        let files = self.list_files()?;
        let peers = self.storage.list_peers()?;
        Ok(VaultSummary {
            vault_id: self.meta.vault_id.clone(),
            entry_count: entries.len(),
            file_count: files.len(),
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
    /// Linked encrypted files are preserved (only the reference to `id` is removed).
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

        // Detach this entry from any linked VaultFiles without deleting those files
        let existing_files = self.list_files()?;
        for mut file in existing_files {
            if file.linked_entry_ids.iter().any(|eid| eid == id) {
                file.linked_entry_ids.retain(|eid| eid != id);
                file.updated_at = now_ms();
                self.write_file_to_crdt(&file)?;
            }
        }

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

    // --- Encrypted Files Library (N:M Linked to Credentials, Out-of-DB Blobs) ---

    pub fn blobs_dir(&self) -> &Path {
        &self.blobs_dir
    }

    pub fn blob_path(&self, blob_hash: &str) -> Result<PathBuf, VaultError> {
        if !is_valid_blob_hash(blob_hash) {
            return Err(VaultError::InvalidBlobHash);
        }
        Ok(self.blobs_dir.join(format!("{blob_hash}.nxb")))
    }

    pub fn has_local_blob(&self, blob_hash: &str) -> bool {
        self.blob_path(blob_hash)
            .map(|p| p.is_file())
            .unwrap_or(false)
    }

    pub fn read_encrypted_blob(&self, blob_hash: &str) -> Result<Option<Vec<u8>>, VaultError> {
        let path = self.blob_path(blob_hash)?;
        if !path.is_file() {
            return Ok(None);
        }
        Ok(Some(std::fs::read(path)?))
    }

    /// Store an already-encrypted `NXB1` blob locally (received via P2P or Google Drive).
    /// Verifies AEAD authentication & BLAKE3 hash integrity before committing to disk.
    pub fn store_encrypted_blob(&self, blob_hash: &str, ciphertext: &[u8]) -> Result<(), VaultError> {
        let path = self.blob_path(blob_hash)?;
        // Verify authenticity and content hash before accepting remote blob
        let plain = self.key.decrypt_chunked(ciphertext, AAD_BLOB_PREFIX)?;
        let actual_hash = blake3_hex(&plain);
        if actual_hash != blob_hash {
            return Err(VaultError::Crypto(CryptoError::DecryptionFailed));
        }

        std::fs::create_dir_all(&self.blobs_dir)?;
        let part = self.blobs_dir.join(format!("{blob_hash}.nxb.part"));
        std::fs::write(&part, ciphertext)?;
        let _ = std::fs::remove_file(&path);
        std::fs::rename(&part, &path)?;
        Ok(())
    }

    /// List all non-deleted files with live `has_local_blob` status.
    pub fn list_files(&self) -> Result<Vec<VaultFile>, VaultError> {
        let files_map = self.doc.get_map("files");
        let deep = files_map.get_deep_value();
        let mut result = Vec::new();

        if let LoroValue::Map(map) = deep {
            for (id, val) in map.iter() {
                if let Some(mut f) = decode_file(id, val) {
                    if !f.deleted {
                        f.has_local_blob = self.has_local_blob(&f.blob_hash);
                        result.push(f);
                    }
                }
            }
        }

        result.sort_by(|a, b| {
            b.favorite
                .cmp(&a.favorite)
                .then_with(|| b.updated_at.cmp(&a.updated_at))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(result)
    }

    pub fn get_file(&self, id: &str) -> Result<Option<VaultFile>, VaultError> {
        let files_map = self.doc.get_map("files");
        let deep = files_map.get_deep_value();
        if let LoroValue::Map(map) = deep {
            if let Some(val) = map.get(id) {
                if let Some(mut f) = decode_file(id, val) {
                    f.has_local_blob = self.has_local_blob(&f.blob_hash);
                    return Ok(Some(f));
                }
            }
        }
        Ok(None)
    }

    /// Encrypt in-memory file bytes into `blobs/<hash>.nxb` (deduplicated) and record metadata in Loro CRDT.
    #[allow(clippy::too_many_arguments)]
    pub fn add_file_bytes(
        &mut self,
        name: String,
        mime_type: String,
        plaintext: &[u8],
        linked_entry_ids: Vec<String>,
        tags: Vec<String>,
        notes: String,
        storage_mode: String,
    ) -> Result<VaultFile, VaultError> {
        let blob_hash = blake3_hex(plaintext);
        let blob_path = self.blob_path(&blob_hash)?;
        if !blob_path.is_file() {
            std::fs::create_dir_all(&self.blobs_dir)?;
            let enc = self.key.encrypt_chunked(plaintext, AAD_BLOB_PREFIX)?;
            let part = self.blobs_dir.join(format!("{blob_hash}.nxb.part"));
            std::fs::write(&part, enc)?;
            std::fs::rename(&part, &blob_path)?;
        }

        let now = now_ms();
        let clean_mode = if storage_mode == "p2p+drive" {
            "p2p+drive".to_string()
        } else {
            "p2p".to_string()
        };

        let file = VaultFile {
            id: Uuid::new_v4().to_string(),
            name,
            mime_type,
            size_bytes: plaintext.len() as u64,
            blob_hash,
            linked_entry_ids: dedup_strings(linked_entry_ids),
            tags: dedup_strings(tags),
            notes,
            favorite: false,
            storage_mode: clean_mode,
            drive_synced: false,
            has_local_blob: true,
            created_at: now,
            updated_at: now,
            deleted: false,
        };

        let before = self.doc.oplog_vv();
        self.write_file_to_crdt(&file)?;
        self.persist_delta_since(&before)?;
        Ok(file)
    }

    /// Stream-encrypt a file directly from disk with O(1) RAM (~2 MiB) for large ZIPs/images/backups.
    #[allow(clippy::too_many_arguments)]
    pub fn add_file_from_path(
        &mut self,
        src_path: &Path,
        name: String,
        mime_type: String,
        linked_entry_ids: Vec<String>,
        tags: Vec<String>,
        notes: String,
        storage_mode: String,
    ) -> Result<VaultFile, VaultError> {
        std::fs::create_dir_all(&self.blobs_dir)?;
        let temp_dst = self.blobs_dir.join(format!("tmp_{}.nxb.part", Uuid::new_v4()));
        let (blob_hash, size_bytes) =
            self.key
                .encrypt_file_chunked(src_path, &temp_dst, AAD_BLOB_PREFIX)?;

        let final_path = self.blob_path(&blob_hash)?;
        if final_path.is_file() {
            let _ = std::fs::remove_file(&temp_dst);
        } else {
            std::fs::rename(&temp_dst, &final_path)?;
        }

        let now = now_ms();
        let clean_mode = if storage_mode == "p2p+drive" {
            "p2p+drive".to_string()
        } else {
            "p2p".to_string()
        };

        let file = VaultFile {
            id: Uuid::new_v4().to_string(),
            name,
            mime_type,
            size_bytes,
            blob_hash,
            linked_entry_ids: dedup_strings(linked_entry_ids),
            tags: dedup_strings(tags),
            notes,
            favorite: false,
            storage_mode: clean_mode,
            drive_synced: false,
            has_local_blob: true,
            created_at: now,
            updated_at: now,
            deleted: false,
        };

        let before = self.doc.oplog_vv();
        self.write_file_to_crdt(&file)?;
        self.persist_delta_since(&before)?;
        Ok(file)
    }

    pub fn update_file_meta(&mut self, input: UpdateFileMeta) -> Result<VaultFile, VaultError> {
        let existing = self
            .get_file(&input.id)?
            .ok_or_else(|| VaultError::FileNotFound(input.id.clone()))?;

        let updated = VaultFile {
            id: existing.id,
            name: input.name,
            mime_type: existing.mime_type,
            size_bytes: existing.size_bytes,
            blob_hash: existing.blob_hash,
            linked_entry_ids: dedup_strings(input.linked_entry_ids),
            tags: dedup_strings(input.tags),
            notes: input.notes,
            favorite: input.favorite,
            storage_mode: if input.storage_mode == "p2p+drive" {
                "p2p+drive".to_string()
            } else {
                "p2p".to_string()
            },
            drive_synced: existing.drive_synced,
            has_local_blob: existing.has_local_blob,
            created_at: existing.created_at,
            updated_at: now_ms(),
            deleted: false,
        };

        let before = self.doc.oplog_vv();
        self.write_file_to_crdt(&updated)?;
        self.persist_delta_since(&before)?;
        Ok(updated)
    }

    pub fn mark_file_drive_synced(&mut self, id: &str, synced: bool) -> Result<(), VaultError> {
        let Some(mut file) = self.get_file(id)? else {
            return Err(VaultError::FileNotFound(id.to_string()));
        };
        file.drive_synced = synced;
        file.updated_at = now_ms();
        let before = self.doc.oplog_vv();
        self.write_file_to_crdt(&file)?;
        self.persist_delta_since(&before)?;
        Ok(())
    }

    /// Synchronize which files are linked to a given credential (`entry_id`).
    pub fn set_entry_linked_files(
        &mut self,
        entry_id: &str,
        desired_file_ids: &[String],
    ) -> Result<(), VaultError> {
        let files = self.list_files()?;
        let before = self.doc.oplog_vv();
        let mut changed = false;

        for mut file in files {
            let should_link = desired_file_ids.iter().any(|fid| fid == &file.id);
            let is_linked = file.linked_entry_ids.iter().any(|eid| eid == entry_id);
            if should_link && !is_linked {
                file.linked_entry_ids.push(entry_id.to_string());
                file.updated_at = now_ms();
                self.write_file_to_crdt(&file)?;
                changed = true;
            } else if !should_link && is_linked {
                file.linked_entry_ids.retain(|eid| eid != entry_id);
                file.updated_at = now_ms();
                self.write_file_to_crdt(&file)?;
                changed = true;
            }
        }

        if changed {
            self.persist_delta_since(&before)?;
        }
        Ok(())
    }

    pub fn delete_file(&mut self, id: &str) -> Result<(), VaultError> {
        let blob_hash_opt = self.get_file(id)?.map(|f| f.blob_hash);
        let files_map = self.doc.get_map("files");
        let file_map = files_map
            .ensure_mergeable_map(id)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;

        let before = self.doc.oplog_vv();
        file_map
            .insert("deleted", true)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        file_map
            .insert("updated_at", now_ms())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        self.doc.commit();
        self.persist_delta_since(&before)?;

        // Garbage-collect local encrypted blob only if no other active file references the same hash
        if let Some(hash) = blob_hash_opt {
            let still_used = self.list_files()?.iter().any(|f| f.blob_hash == hash);
            if !still_used {
                if let Ok(path) = self.blob_path(&hash) {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        Ok(())
    }

    pub fn decrypt_file_bytes(&self, id: &str) -> Result<(VaultFile, Vec<u8>), VaultError> {
        let file = self
            .get_file(id)?
            .ok_or_else(|| VaultError::FileNotFound(id.to_string()))?;
        let enc = self
            .read_encrypted_blob(&file.blob_hash)?
            .ok_or_else(|| VaultError::BlobMissing(file.blob_hash.clone()))?;
        let plain = self.key.decrypt_chunked(&enc, AAD_BLOB_PREFIX)?;
        Ok((file, plain))
    }

    pub fn export_file_to_path(&self, id: &str, dst_path: &Path) -> Result<VaultFile, VaultError> {
        let file = self
            .get_file(id)?
            .ok_or_else(|| VaultError::FileNotFound(id.to_string()))?;
        let blob_path = self.blob_path(&file.blob_hash)?;
        if !blob_path.is_file() {
            return Err(VaultError::BlobMissing(file.blob_hash));
        }
        self.key
            .decrypt_file_chunked(&blob_path, dst_path, AAD_BLOB_PREFIX)?;
        Ok(file)
    }

    // --- Optional Encrypted Google Drive (`drive.appdata`) Config ---

    pub fn get_drive_config(&self) -> Result<DriveCloudConfig, VaultError> {
        let settings = self.doc.get_map("settings");
        let deep = settings.get_deep_value();
        if let LoroValue::Map(map) = deep {
            if let Some(LoroValue::String(raw)) = map.get("drive_config_json") {
                if let Ok(cfg) = serde_json::from_str::<DriveCloudConfig>(raw.as_str()) {
                    return Ok(cfg);
                }
            }
        }
        Ok(DriveCloudConfig::default())
    }

    pub fn set_drive_config(&mut self, cfg: DriveCloudConfig) -> Result<(), VaultError> {
        let json = serde_json::to_string(&cfg).unwrap_or_else(|_| "{}".to_string());
        let settings = self.doc.get_map("settings");
        let before = self.doc.oplog_vv();
        settings
            .insert("drive_config_json", json.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        self.doc.commit();
        self.persist_delta_since(&before)?;
        Ok(())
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

    fn write_file_to_crdt(&self, file: &VaultFile) -> Result<(), VaultError> {
        let files_map = self.doc.get_map("files");
        let f_map = files_map
            .ensure_mergeable_map(&file.id)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;

        let links_json =
            serde_json::to_string(&file.linked_entry_ids).unwrap_or_else(|_| "[]".to_string());
        let tags_json = serde_json::to_string(&file.tags).unwrap_or_else(|_| "[]".to_string());

        f_map
            .insert("name", file.name.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        f_map
            .insert("mime_type", file.mime_type.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        f_map
            .insert("size_bytes", file.size_bytes as i64)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        f_map
            .insert("blob_hash", file.blob_hash.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        f_map
            .insert("linked_entry_ids", links_json.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        f_map
            .insert("tags", tags_json.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        f_map
            .insert("notes", file.notes.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        f_map
            .insert("favorite", file.favorite)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        f_map
            .insert("storage_mode", file.storage_mode.as_str())
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        f_map
            .insert("drive_synced", file.drive_synced)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        f_map
            .insert("created_at", file.created_at)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        f_map
            .insert("updated_at", file.updated_at)
            .map_err(|e| VaultError::Crdt(e.to_string()))?;
        f_map
            .insert("deleted", file.deleted)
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

fn decode_file(id: &str, val: &LoroValue) -> Option<VaultFile> {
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

    let linked_entry_ids: Vec<String> =
        serde_json::from_str(&get_str("linked_entry_ids")).unwrap_or_default();
    let tags: Vec<String> = serde_json::from_str(&get_str("tags")).unwrap_or_default();
    let storage_mode = {
        let raw = get_str("storage_mode");
        if raw.is_empty() {
            "p2p".to_string()
        } else {
            raw
        }
    };

    Some(VaultFile {
        id: id.to_string(),
        name: get_str("name"),
        mime_type: get_str("mime_type"),
        size_bytes: get_i64("size_bytes").max(0) as u64,
        blob_hash: get_str("blob_hash"),
        linked_entry_ids,
        tags,
        notes: get_str("notes"),
        favorite: get_bool("favorite"),
        storage_mode,
        drive_synced: get_bool("drive_synced"),
        has_local_blob: false,
        created_at: get_i64("created_at"),
        updated_at: get_i64("updated_at"),
        deleted: get_bool("deleted"),
    })
}

fn dedup_strings(items: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for item in items {
        let trimmed = item.trim().to_string();
        if !trimmed.is_empty() && !out.contains(&trimmed) {
            out.push(trimmed);
        }
    }
    out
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

    #[test]
    fn encrypted_files_nm_links_and_dedup() {
        let dir = env::temp_dir().join(format!("nexo_files_test_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("nexo.db");

        let mut vault = Vault::create(&db, "master-pass-123", KdfParams::fast_for_test()).unwrap();
        let e1 = vault
            .create_entry(NewEntry {
                title: "Banco".into(),
                url: "https://banco.test".into(),
                username: "u1".into(),
                password: "p1".into(),
                notes: "".into(),
                tags: vec![],
                favorite: false,
            })
            .unwrap();
        let e2 = vault
            .create_entry(NewEntry {
                title: "Gobierno".into(),
                url: "https://gob.test".into(),
                username: "u2".into(),
                password: "p2".into(),
                notes: "".into(),
                tags: vec![],
                favorite: false,
            })
            .unwrap();

        let payload = b"PDF-DNI-CONFIDENCIAL-123456";
        let f1 = vault
            .add_file_bytes(
                "DNI.pdf".into(),
                "application/pdf".into(),
                payload,
                vec![e1.id.clone(), e2.id.clone()],
                vec!["Identidad".into()],
                "Escaneo oficial".into(),
                "p2p".into(),
            )
            .unwrap();
        assert!(f1.has_local_blob);
        assert_eq!(f1.linked_entry_ids.len(), 2);

        // Deleting entry e1 must NOT delete the file, only detach e1
        vault.delete_entry(&e1.id).unwrap();
        let f1_after = vault.get_file(&f1.id).unwrap().unwrap();
        assert_eq!(f1_after.linked_entry_ids, vec![e2.id.clone()]);

        // Decryption recovers exact bytes
        let (_, plain) = vault.decrypt_file_bytes(&f1.id).unwrap();
        assert_eq!(plain, payload);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

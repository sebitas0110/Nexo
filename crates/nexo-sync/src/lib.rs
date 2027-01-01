pub mod protocol;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use iroh::{endpoint::presets, Endpoint, EndpointAddr, SecretKey};
use nexo_core::Vault;
use protocol::{read_frame, write_frame, PairingTicket, ProtocolError, SyncMessage, NEXO_ALPN};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::sync::Mutex;

#[derive(Debug, Error)]
pub enum SyncError {
    #[error("iroh error: {0}")]
    Iroh(String),
    #[error("protocol error: {0}")]
    Protocol(#[from] ProtocolError),
    #[error("vault error: {0}")]
    Vault(#[from] nexo_core::VaultError),
    #[error("vault is locked")]
    VaultLocked,
    #[error("vault mismatch: remote vault {remote} != local {local}")]
    VaultMismatch { local: String, remote: String },
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncStatus {
    pub node_id: String,
    pub device_name: String,
    pub online: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncResult {
    pub peer_node_id: String,
    pub peer_name: String,
    pub bytes_received: usize,
    pub bytes_sent: usize,
}

pub struct P2pNode {
    endpoint: Endpoint,
    device_name: String,
}

impl P2pNode {
    /// Start an Iroh QUIC P2P endpoint with a persistent Ed25519 identity key on disk.
    pub async fn start(key_path: &Path, device_name: String) -> Result<Self, SyncError> {
        let secret_key = load_or_create_secret_key(key_path)?;
        let endpoint = Endpoint::builder(presets::N0)
            .secret_key(secret_key)
            .alpns(vec![NEXO_ALPN.to_vec()])
            .bind()
            .await
            .map_err(|e| SyncError::Iroh(e.to_string()))?;

        Ok(Self {
            endpoint,
            device_name,
        })
    }

    pub fn node_id(&self) -> String {
        self.endpoint.id().to_string()
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    pub fn status(&self) -> SyncStatus {
        SyncStatus {
            node_id: self.node_id(),
            device_name: self.device_name.clone(),
            online: true,
        }
    }

    /// Build a pairing ticket (QR / string) for another device to sync with this node.
    pub fn create_pairing_ticket(&self, vault: &Vault) -> Result<PairingTicket, SyncError> {
        let addr = self.endpoint.addr();
        let endpoint_addr_json =
            serde_json::to_string(&addr).map_err(|e| SyncError::Iroh(e.to_string()))?;
        let meta = vault.meta();
        Ok(PairingTicket {
            endpoint_addr_json,
            device_name: self.device_name.clone(),
            vault_id: meta.vault_id.clone(),
            salt_b64: URL_SAFE_NO_PAD.encode(&meta.salt),
            kdf_params: meta.kdf_params,
        })
    }

    /// Spawn a background accept loop that handles incoming P2P sync sessions from peers.
    pub fn spawn_accept_loop(
        self: &Arc<Self>,
        vault_slot: Arc<Mutex<Option<Vault>>>,
        on_synced: Arc<dyn Fn() + Send + Sync>,
    ) {
        let endpoint = self.endpoint.clone();
        let device_name = self.device_name.clone();

        tokio::spawn(async move {
            while let Some(incoming) = endpoint.accept().await {
                let vault_slot = vault_slot.clone();
                let device_name = device_name.clone();
                let on_synced = on_synced.clone();

                tokio::spawn(async move {
                    let Ok(conn) = incoming.await else {
                        return;
                    };
                    let peer_id = conn.remote_id().to_string();
                    let Ok((mut send, mut recv)) = conn.accept_bi().await else {
                        return;
                    };

                    match read_frame(&mut recv).await {
                        Ok(SyncMessage::BlobRequest {
                            vault_id: remote_vault_id,
                            blob_hash,
                        }) => {
                            let resp = {
                                let guard = vault_slot.lock().await;
                                match guard.as_ref() {
                                    Some(vault) if vault.vault_id() == remote_vault_id => {
                                        match vault.read_encrypted_blob(&blob_hash) {
                                            Ok(Some(bytes)) => SyncMessage::BlobResponse {
                                                found: true,
                                                blob_hash,
                                                encrypted_blob: bytes,
                                            },
                                            _ => SyncMessage::BlobResponse {
                                                found: false,
                                                blob_hash,
                                                encrypted_blob: Vec::new(),
                                            },
                                        }
                                    }
                                    _ => SyncMessage::BlobResponse {
                                        found: false,
                                        blob_hash,
                                        encrypted_blob: Vec::new(),
                                    },
                                }
                            };
                            let _ = write_frame(&mut send, &resp).await;
                            let _ = send.finish();
                            let _ = send.stopped().await;
                        }
                        Ok(SyncMessage::Hello {
                            vault_id: remote_vault_id,
                            device_name: remote_name,
                            endpoint_addr_json: remote_addr_json,
                            version_vector: remote_vv,
                        }) => {
                            let response = {
                                let guard = vault_slot.lock().await;
                                match guard.as_ref() {
                                    None => SyncMessage::Ack {
                                        ok: false,
                                        message: "Remote vault is currently locked".into(),
                                    },
                                    Some(vault) => {
                                        if vault.vault_id() != remote_vault_id {
                                            SyncMessage::Ack {
                                                ok: false,
                                                message: "Vault ID mismatch".into(),
                                            }
                                        } else {
                                            match vault.export_encrypted_sync_payload(&remote_vv) {
                                                Ok(payload) => SyncMessage::DeltaResponse {
                                                    vault_id: vault.vault_id().to_string(),
                                                    device_name: device_name.clone(),
                                                    version_vector: vault.export_version_vector(),
                                                    encrypted_payload: payload,
                                                },
                                                Err(e) => SyncMessage::Ack {
                                                    ok: false,
                                                    message: e.to_string(),
                                                },
                                            }
                                        }
                                    }
                                }
                            };

                            if write_frame(&mut send, &response).await.is_err() {
                                return;
                            }

                            if matches!(response, SyncMessage::Ack { .. }) {
                                let _ = send.finish();
                                let _ = send.stopped().await;
                                return;
                            }

                            if let Ok(SyncMessage::DeltaPush { encrypted_payload }) =
                                read_frame(&mut recv).await
                            {
                                let ack = {
                                    let mut guard = vault_slot.lock().await;
                                    match guard.as_mut() {
                                        None => SyncMessage::Ack {
                                            ok: false,
                                            message: "Vault locked during sync".into(),
                                        },
                                        Some(vault) => {
                                            match vault
                                                .import_encrypted_sync_payload(&encrypted_payload)
                                            {
                                                Ok(()) => {
                                                    let _ = vault.add_or_update_peer(
                                                        peer_id.clone(),
                                                        remote_name,
                                                        remote_addr_json,
                                                    );
                                                    let _ = vault.mark_peer_synced(&peer_id);
                                                    on_synced();
                                                    SyncMessage::Ack {
                                                        ok: true,
                                                        message: "Synced".into(),
                                                    }
                                                }
                                                Err(e) => SyncMessage::Ack {
                                                    ok: false,
                                                    message: e.to_string(),
                                                },
                                            }
                                        }
                                    }
                                };
                                let _ = write_frame(&mut send, &ack).await;
                                let _ = send.finish();
                                let _ = send.stopped().await;
                            }
                        }
                        _ => {}
                    }
                });
            }
        });
    }

    /// Connect to an already-trusted peer by its stored `EndpointAddr` JSON without holding
    /// the vault mutex across network I/O (prevents UI freezes when a peer is offline).
    pub async fn sync_with_addr_json_slot(
        &self,
        endpoint_addr_json: &str,
        vault_slot: &Arc<Mutex<Option<Vault>>>,
    ) -> Result<SyncResult, SyncError> {
        let addr: EndpointAddr = serde_json::from_str(endpoint_addr_json)
            .map_err(|e| SyncError::Iroh(e.to_string()))?;
        let peer_node_id = addr.id.to_string();
        if peer_node_id == self.node_id() {
            return Err(SyncError::Iroh(
                "No puedes sincronizar este dispositivo consigo mismo".into(),
            ));
        }

        // 1. Snapshot vault_id & VersionVector under brief lock, then release immediately.
        let (vault_id, local_vv) = {
            let guard = vault_slot.lock().await;
            let vault = guard.as_ref().ok_or(SyncError::VaultLocked)?;
            (vault.vault_id().to_string(), vault.export_version_vector())
        };

        // 2. Network connect + handshake with strict timeout (NO mutex held!).
        let conn = tokio::time::timeout(
            Duration::from_secs(6),
            self.endpoint.connect(addr, NEXO_ALPN),
        )
        .await
        .map_err(|_| SyncError::Iroh("Tiempo de espera agotado al conectar con el dispositivo".into()))?
        .map_err(|e| SyncError::Iroh(e.to_string()))?;

        let (mut send, mut recv) = tokio::time::timeout(Duration::from_secs(6), conn.open_bi())
            .await
            .map_err(|_| SyncError::Iroh("Timeout abriendo canal QUIC".into()))?
            .map_err(|e| SyncError::Iroh(e.to_string()))?;

        let my_addr_json = serde_json::to_string(&self.endpoint.addr()).unwrap_or_default();

        let hello = SyncMessage::Hello {
            vault_id,
            device_name: self.device_name.clone(),
            endpoint_addr_json: my_addr_json,
            version_vector: local_vv,
        };
        tokio::time::timeout(Duration::from_secs(6), write_frame(&mut send, &hello))
            .await
            .map_err(|_| SyncError::Iroh("Timeout enviando saludo P2P".into()))??;

        let resp = tokio::time::timeout(Duration::from_secs(10), read_frame(&mut recv))
            .await
            .map_err(|_| SyncError::Iroh("Timeout recibiendo respuesta P2P".into()))??;

        let (peer_name, remote_vv, incoming_payload) = match resp {
            SyncMessage::DeltaResponse {
                device_name,
                version_vector,
                encrypted_payload,
                ..
            } => (device_name, version_vector, encrypted_payload),
            SyncMessage::Ack { ok: false, message } => {
                conn.close(0u32.into(), b"err");
                return Err(SyncError::Iroh(message));
            }
            _ => {
                conn.close(0u32.into(), b"err");
                return Err(SyncError::Iroh("Unexpected sync response".into()));
            }
        };

        let bytes_received = incoming_payload.len();

        // 3. Apply incoming deltas & compute outgoing deltas under brief lock, then release!
        let outgoing_payload = {
            let mut guard = vault_slot.lock().await;
            let vault = guard.as_mut().ok_or(SyncError::VaultLocked)?;
            vault.import_encrypted_sync_payload(&incoming_payload)?;
            vault.export_encrypted_sync_payload(&remote_vv)?
        };
        let bytes_sent = outgoing_payload.len();

        // 4. Send outgoing deltas & await commit Ack (NO mutex held!).
        tokio::time::timeout(
            Duration::from_secs(10),
            write_frame(
                &mut send,
                &SyncMessage::DeltaPush {
                    encrypted_payload: outgoing_payload,
                },
            ),
        )
        .await
        .map_err(|_| SyncError::Iroh("Timeout enviando deltas".into()))??;
        let _ = send.finish();

        let ack = tokio::time::timeout(Duration::from_secs(10), read_frame(&mut recv))
            .await
            .map_err(|_| SyncError::Iroh("Timeout esperando confirmación".into()))??;

        conn.close(0u32.into(), b"done");

        match ack {
            SyncMessage::Ack { ok: true, .. } => {
                let guard = vault_slot.lock().await;
                if let Some(vault) = guard.as_ref() {
                    let _ = vault.add_or_update_peer(
                        peer_node_id.clone(),
                        peer_name.clone(),
                        endpoint_addr_json.to_string(),
                    );
                    let _ = vault.mark_peer_synced(&peer_node_id);
                }
                Ok(SyncResult {
                    peer_node_id,
                    peer_name,
                    bytes_received,
                    bytes_sent,
                })
            }
            SyncMessage::Ack { ok: false, message } => Err(SyncError::Iroh(message)),
            _ => Err(SyncError::Iroh("Missing sync ack".into())),
        }
    }

    /// Connect to a peer using a PairingTicket without holding the vault mutex across I/O.
    pub async fn sync_with_ticket_slot(
        &self,
        ticket: &PairingTicket,
        vault_slot: &Arc<Mutex<Option<Vault>>>,
    ) -> Result<SyncResult, SyncError> {
        {
            let guard = vault_slot.lock().await;
            let vault = guard.as_ref().ok_or(SyncError::VaultLocked)?;
            if vault.vault_id() != ticket.vault_id {
                return Err(SyncError::VaultMismatch {
                    local: vault.vault_id().to_string(),
                    remote: ticket.vault_id.clone(),
                });
            }
        }
        self.sync_with_addr_json_slot(&ticket.endpoint_addr_json, vault_slot)
            .await
    }

    /// Connect to a peer using a PairingTicket and perform bidirectional encrypted CRDT sync.
    pub async fn sync_with_ticket(
        &self,
        ticket: &PairingTicket,
        vault: &mut Vault,
    ) -> Result<SyncResult, SyncError> {
        if vault.vault_id() != ticket.vault_id {
            return Err(SyncError::VaultMismatch {
                local: vault.vault_id().to_string(),
                remote: ticket.vault_id.clone(),
            });
        }
        self.sync_with_addr_json(&ticket.endpoint_addr_json, vault)
            .await
    }

    /// Connect to an already-trusted peer by its stored `EndpointAddr` JSON and sync deltas.
    pub async fn sync_with_addr_json(
        &self,
        endpoint_addr_json: &str,
        vault: &mut Vault,
    ) -> Result<SyncResult, SyncError> {
        let addr: EndpointAddr = serde_json::from_str(endpoint_addr_json)
            .map_err(|e| SyncError::Iroh(e.to_string()))?;
        let peer_node_id = addr.id.to_string();
        if peer_node_id == self.node_id() {
            return Err(SyncError::Iroh(
                "No puedes sincronizar este dispositivo consigo mismo".into(),
            ));
        }

        let conn = self
            .endpoint
            .connect(addr, NEXO_ALPN)
            .await
            .map_err(|e| SyncError::Iroh(e.to_string()))?;

        let (mut send, mut recv) = conn
            .open_bi()
            .await
            .map_err(|e| SyncError::Iroh(e.to_string()))?;

        let my_addr_json = serde_json::to_string(&self.endpoint.addr()).unwrap_or_default();

        // 1. Send Hello with our current VersionVector
        let hello = SyncMessage::Hello {
            vault_id: vault.vault_id().to_string(),
            device_name: self.device_name.clone(),
            endpoint_addr_json: my_addr_json,
            version_vector: vault.export_version_vector(),
        };
        write_frame(&mut send, &hello).await?;

        // 2. Receive peer's VersionVector and missing encrypted deltas
        let resp = read_frame(&mut recv).await?;
        let (peer_name, remote_vv, incoming_payload) = match resp {
            SyncMessage::DeltaResponse {
                device_name,
                version_vector,
                encrypted_payload,
                ..
            } => (device_name, version_vector, encrypted_payload),
            SyncMessage::Ack { ok: false, message } => {
                return Err(SyncError::Iroh(message));
            }
            _ => return Err(SyncError::Iroh("Unexpected sync response".into())),
        };

        let bytes_received = incoming_payload.len();
        vault.import_encrypted_sync_payload(&incoming_payload)?;

        // 3. Send back only the encrypted deltas that the peer is missing
        let outgoing_payload = vault.export_encrypted_sync_payload(&remote_vv)?;
        let bytes_sent = outgoing_payload.len();
        write_frame(
            &mut send,
            &SyncMessage::DeltaPush {
                encrypted_payload: outgoing_payload,
            },
        )
        .await?;
        let _ = send.finish();

        // 4. Wait for atomic commit acknowledgement
        let res = match read_frame(&mut recv).await? {
            SyncMessage::Ack { ok: true, .. } => {
                let _ = vault.add_or_update_peer(
                    peer_node_id.clone(),
                    peer_name.clone(),
                    endpoint_addr_json.to_string(),
                );
                let _ = vault.mark_peer_synced(&peer_node_id);
                Ok(SyncResult {
                    peer_node_id,
                    peer_name,
                    bytes_received,
                    bytes_sent,
                })
            }
            SyncMessage::Ack { ok: false, message } => Err(SyncError::Iroh(message)),
            _ => Err(SyncError::Iroh("Missing sync ack".into())),
        };
        conn.close(0u32.into(), b"done");
        res
    }

    /// Bootstrap a brand-new device from an existing peer's PairingTicket + master password.
    pub async fn bootstrap_from_ticket(
        &self,
        ticket: &PairingTicket,
        vault_path: &Path,
        master_password: &str,
    ) -> Result<(Vault, SyncResult), SyncError> {
        let addr: EndpointAddr = serde_json::from_str(&ticket.endpoint_addr_json)
            .map_err(|e| SyncError::Iroh(e.to_string()))?;
        let peer_node_id = addr.id.to_string();

        let conn = self
            .endpoint
            .connect(addr, NEXO_ALPN)
            .await
            .map_err(|e| SyncError::Iroh(e.to_string()))?;

        let (mut send, mut recv) = conn
            .open_bi()
            .await
            .map_err(|e| SyncError::Iroh(e.to_string()))?;

        let my_addr_json = serde_json::to_string(&self.endpoint.addr()).unwrap_or_default();

        // Request full encrypted snapshot by sending empty version_vector
        write_frame(
            &mut send,
            &SyncMessage::Hello {
                vault_id: ticket.vault_id.clone(),
                device_name: self.device_name.clone(),
                endpoint_addr_json: my_addr_json,
                version_vector: Vec::new(),
            },
        )
        .await?;

        let (peer_name, encrypted_snapshot) = match read_frame(&mut recv).await? {
            SyncMessage::DeltaResponse {
                device_name,
                encrypted_payload,
                ..
            } => (device_name, encrypted_payload),
            SyncMessage::Ack { ok: false, message } => return Err(SyncError::Iroh(message)),
            _ => return Err(SyncError::Iroh("Unexpected bootstrap response".into())),
        };

        let salt = URL_SAFE_NO_PAD
            .decode(&ticket.salt_b64)
            .map_err(ProtocolError::from)?;

        let bytes_received = encrypted_snapshot.len();
        let vault = Vault::create_from_remote(
            vault_path,
            ticket.vault_id.clone(),
            salt,
            ticket.kdf_params,
            master_password,
            &encrypted_snapshot,
        )?;

        // Send empty DeltaPush and wait for Ack
        write_frame(
            &mut send,
            &SyncMessage::DeltaPush {
                encrypted_payload: Vec::new(),
            },
        )
        .await?;
        let _ = send.finish();
        let _ = read_frame(&mut recv).await;
        conn.close(0u32.into(), b"done");

        let _ = vault.add_or_update_peer(
            peer_node_id.clone(),
            peer_name.clone(),
            ticket.endpoint_addr_json.clone(),
        );
        let _ = vault.mark_peer_synced(&peer_node_id);

        Ok((
            vault,
            SyncResult {
                peer_node_id,
                peer_name,
                bytes_received,
                bytes_sent: 0,
            },
        ))
    }

    /// Request an encrypted `NXB1` blob on demand from a trusted peer over QUIC.
    pub async fn fetch_blob_from_peer(
        &self,
        endpoint_addr_json: &str,
        vault_id: &str,
        blob_hash: &str,
    ) -> Result<Option<Vec<u8>>, SyncError> {
        let addr: EndpointAddr = serde_json::from_str(endpoint_addr_json)
            .map_err(|e| SyncError::Iroh(e.to_string()))?;
        if addr.id.to_string() == self.node_id() {
            return Ok(None);
        }

        let conn = tokio::time::timeout(
            Duration::from_secs(6),
            self.endpoint.connect(addr, NEXO_ALPN),
        )
        .await
        .map_err(|_| SyncError::Iroh("Tiempo de espera agotado conectando al dispositivo".into()))?
        .map_err(|e| SyncError::Iroh(e.to_string()))?;

        let (mut send, mut recv) = tokio::time::timeout(Duration::from_secs(6), conn.open_bi())
            .await
            .map_err(|_| SyncError::Iroh("Timeout abriendo canal QUIC para archivo".into()))?
            .map_err(|e| SyncError::Iroh(e.to_string()))?;

        write_frame(
            &mut send,
            &SyncMessage::BlobRequest {
                vault_id: vault_id.to_string(),
                blob_hash: blob_hash.to_string(),
            },
        )
        .await?;
        let _ = send.finish();

        let resp = tokio::time::timeout(Duration::from_secs(30), read_frame(&mut recv))
            .await
            .map_err(|_| SyncError::Iroh("Timeout descargando archivo cifrado P2P".into()))??;

        conn.close(0u32.into(), b"done");

        match resp {
            SyncMessage::BlobResponse {
                found: true,
                encrypted_blob,
                ..
            } => Ok(Some(encrypted_blob)),
            _ => Ok(None),
        }
    }

    pub async fn close(self) {
        self.endpoint.close().await;
    }
}

fn load_or_create_secret_key(path: &Path) -> Result<SecretKey, SyncError> {
    if path.exists() {
        let bytes = std::fs::read(path)?;
        if bytes.len() == 32 {
            let mut arr = [0u8; 32];
            arr.copy_from_slice(&bytes);
            return Ok(SecretKey::from_bytes(&arr));
        }
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut bytes = [0u8; 32];
    rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut bytes);
    std::fs::write(path, bytes)?;
    Ok(SecretKey::from_bytes(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexo_core::NewEntry;
    use nexo_crypto::KdfParams;

    #[test]
    fn pairing_ticket_roundtrip_and_qr() {
        let ticket = PairingTicket {
            endpoint_addr_json: r#"{"id":"test"}"#.into(),
            device_name: "Mi PC".into(),
            vault_id: "vault-123".into(),
            salt_b64: "AAAAAAAAAAAAAAAAAAAAAA".into(),
            kdf_params: KdfParams::fast_for_test(),
        };
        let encoded = ticket.encode().expect("encode");
        assert!(encoded.starts_with("nx1:"));
        let decoded = PairingTicket::decode(&encoded).expect("decode");
        assert_eq!(decoded.vault_id, "vault-123");
        assert_eq!(decoded.device_name, "Mi PC");

        let svg = ticket.to_qr_svg().expect("qr svg");
        assert!(svg.contains("<svg"));
    }

    #[tokio::test]
    async fn p2p_bootstrap_and_bidirectional_sync() {
        let tmp = std::env::temp_dir().join(format!("nexo_p2p_{}", rand::random::<u64>()));
        std::fs::create_dir_all(&tmp).unwrap();

        let pc_db = tmp.join("pc.db");
        let mob_db = tmp.join("mob.db");
        let pc_key = tmp.join("pc.key");
        let mob_key = tmp.join("mob.key");

        let mut pc_vault = Vault::create(&pc_db, "master-pass-99", KdfParams::fast_for_test()).unwrap();
        pc_vault
            .create_entry(NewEntry {
                title: "GitHub".into(),
                url: "https://github.com".into(),
                username: "dev".into(),
                password: "secret-1".into(),
                notes: "".into(),
                tags: vec![],
                favorite: true,
            })
            .unwrap();

        let pc_slot = Arc::new(Mutex::new(Some(pc_vault)));
        let pc_node = Arc::new(P2pNode::start(&pc_key, "PC".into()).await.unwrap());
        pc_node.spawn_accept_loop(pc_slot.clone(), Arc::new(|| {}));

        let ticket = {
            let guard = pc_slot.lock().await;
            pc_node.create_pairing_ticket(guard.as_ref().unwrap()).unwrap()
        };

        let mob_node = P2pNode::start(&mob_key, "Android".into()).await.unwrap();
        let (mut mob_vault, boot_res) = mob_node
            .bootstrap_from_ticket(&ticket, &mob_db, "master-pass-99")
            .await
            .unwrap();
        assert!(boot_res.bytes_received > 0);
        assert_eq!(mob_vault.list_entries().unwrap().len(), 1);

        // Mobile adds a new entry offline, then syncs back to PC
        mob_vault
            .create_entry(NewEntry {
                title: "Gmail".into(),
                url: "https://mail.google.com".into(),
                username: "me@gmail.com".into(),
                password: "secret-2".into(),
                notes: "".into(),
                tags: vec![],
                favorite: false,
            })
            .unwrap();

        let sync_res = mob_node.sync_with_ticket(&ticket, &mut mob_vault).await.unwrap();
        assert!(sync_res.bytes_sent > 0);

        let pc_entries = pc_slot.lock().await.as_ref().unwrap().list_entries().unwrap();
        assert_eq!(pc_entries.len(), 2);

        mob_node.close().await;
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

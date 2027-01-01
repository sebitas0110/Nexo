mod drive;
mod updater;

use std::path::PathBuf;
use std::sync::Arc;

use base64::{engine::general_purpose::STANDARD as BASE64_STD, Engine};
use nexo_core::{
    DriveCloudConfig, NewEntry, TrustedPeer, UpdateEntry, UpdateFileMeta, Vault, VaultEntry,
    VaultFile, VaultSummary,
};
use nexo_crypto::{generate_password, KdfParams, PasswordOptions};
use nexo_sync::{
    protocol::PairingTicket, P2pNode, SyncResult, SyncStatus,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Mutex;

pub struct AppState {
    vault_path: PathBuf,
    node_key_path: PathBuf,
    vault: Arc<Mutex<Option<Vault>>>,
    p2p: Arc<Mutex<Option<Arc<P2pNode>>>>,
}

#[derive(Serialize)]
struct VaultStateInfo {
    initialized: bool,
    unlocked: bool,
    summary: Option<VaultSummary>,
}

#[derive(Serialize)]
struct PairingPayload {
    ticket: String,
    qr_svg: String,
    node_id: String,
    device_name: String,
}

async fn ensure_p2p_started_raw(
    node_key_path: PathBuf,
    vault_slot: Arc<Mutex<Option<Vault>>>,
    p2p_slot: Arc<Mutex<Option<Arc<P2pNode>>>>,
    app: AppHandle,
) -> Result<Arc<P2pNode>, String> {
    let mut guard = p2p_slot.lock().await;
    if let Some(node) = guard.as_ref() {
        return Ok(node.clone());
    }

    let device_name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| {
            if cfg!(target_os = "android") {
                "Android".to_string()
            } else if cfg!(target_os = "ios") {
                "iPhone".to_string()
            } else {
                "Nexo Device".to_string()
            }
        });

    let node = Arc::new(
        P2pNode::start(&node_key_path, device_name)
            .await
            .map_err(|e| e.to_string())?,
    );

    let app_handle = app.clone();
    node.spawn_accept_loop(
        vault_slot,
        Arc::new(move || {
            let _ = app_handle.emit("vault-synced", ());
        }),
    );

    *guard = Some(node.clone());
    Ok(node)
}

async fn ensure_p2p_started(
    state: &AppState,
    app: &AppHandle,
) -> Result<Arc<P2pNode>, String> {
    ensure_p2p_started_raw(
        state.node_key_path.clone(),
        state.vault.clone(),
        state.p2p.clone(),
        app.clone(),
    )
    .await
}

fn spawn_auto_sync_all_peers(
    node_key_path: PathBuf,
    vault_slot: Arc<Mutex<Option<Vault>>>,
    p2p_slot: Arc<Mutex<Option<Arc<P2pNode>>>>,
    app: AppHandle,
) {
    tokio::spawn(async move {
        let Ok(node) =
            ensure_p2p_started_raw(node_key_path, vault_slot.clone(), p2p_slot, app.clone()).await
        else {
            return;
        };

        let peer_addrs: Vec<String> = {
            let guard = vault_slot.lock().await;
            match guard.as_ref() {
                Some(v) => v
                    .list_peers()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|p| p.endpoint_addr_json)
                    .filter(|s| !s.is_empty())
                    .collect(),
                None => return,
            }
        };

        let mut received_any = false;
        for addr_json in peer_addrs {
            if let Ok(res) = node.sync_with_addr_json_slot(&addr_json, &vault_slot).await {
                if res.bytes_received > 0 {
                    received_any = true;
                }
            }
        }
        if received_any {
            let _ = app.emit("vault-synced", ());
        }
    });
}

#[tauri::command]
async fn get_vault_state(state: State<'_, AppState>) -> Result<VaultStateInfo, String> {
    let initialized = Vault::is_initialized(&state.vault_path).map_err(|e| e.to_string())?;
    let guard = state.vault.lock().await;
    let unlocked = guard.is_some();
    let summary = match guard.as_ref() {
        Some(v) => Some(v.summary().map_err(|e| e.to_string())?),
        None => None,
    };
    Ok(VaultStateInfo {
        initialized,
        unlocked,
        summary,
    })
}

#[tauri::command]
async fn create_vault(
    master_password: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<VaultSummary, String> {
    if master_password.len() < 8 {
        return Err("La contraseña maestra debe tener al menos 8 caracteres".into());
    }
    let path = state.vault_path.clone();
    let vault = tokio::task::spawn_blocking(move || {
        Vault::create(&path, &master_password, KdfParams::default())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;

    let summary = vault.summary().map_err(|e| e.to_string())?;
    *state.vault.lock().await = Some(vault);
    spawn_auto_sync_all_peers(
        state.node_key_path.clone(),
        state.vault.clone(),
        state.p2p.clone(),
        app,
    );
    Ok(summary)
}

#[tauri::command]
async fn unlock_vault(
    master_password: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<VaultSummary, String> {
    let path = state.vault_path.clone();
    let vault = tokio::task::spawn_blocking(move || Vault::unlock(&path, &master_password))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;

    let summary = vault.summary().map_err(|e| e.to_string())?;
    *state.vault.lock().await = Some(vault);
    spawn_auto_sync_all_peers(
        state.node_key_path.clone(),
        state.vault.clone(),
        state.p2p.clone(),
        app,
    );
    Ok(summary)
}

#[tauri::command]
async fn lock_vault(state: State<'_, AppState>) -> Result<(), String> {
    // Dropping Vault automatically zeroizes VaultKey in RAM.
    *state.vault.lock().await = None;
    Ok(())
}

#[tauri::command]
async fn list_entries(state: State<'_, AppState>) -> Result<Vec<VaultEntry>, String> {
    let guard = state.vault.lock().await;
    let vault = guard.as_ref().ok_or("La bóveda está bloqueada")?;
    vault.list_entries().map_err(|e| e.to_string())
}

#[tauri::command]
async fn create_entry(
    entry: NewEntry,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<VaultEntry, String> {
    let created = {
        let mut guard = state.vault.lock().await;
        let vault = guard.as_mut().ok_or("La bóveda está bloqueada")?;
        vault.create_entry(entry).map_err(|e| e.to_string())?
    };
    spawn_auto_sync_all_peers(
        state.node_key_path.clone(),
        state.vault.clone(),
        state.p2p.clone(),
        app,
    );
    Ok(created)
}

#[tauri::command]
async fn update_entry(
    entry: UpdateEntry,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<VaultEntry, String> {
    let updated = {
        let mut guard = state.vault.lock().await;
        let vault = guard.as_mut().ok_or("La bóveda está bloqueada")?;
        vault.update_entry(entry).map_err(|e| e.to_string())?
    };
    spawn_auto_sync_all_peers(
        state.node_key_path.clone(),
        state.vault.clone(),
        state.p2p.clone(),
        app,
    );
    Ok(updated)
}

#[tauri::command]
async fn delete_entry(
    id: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), String> {
    {
        let mut guard = state.vault.lock().await;
        let vault = guard.as_mut().ok_or("La bóveda está bloqueada")?;
        vault.delete_entry(&id).map_err(|e| e.to_string())?;
    }
    spawn_auto_sync_all_peers(
        state.node_key_path.clone(),
        state.vault.clone(),
        state.p2p.clone(),
        app,
    );
    Ok(())
}

#[tauri::command]
async fn sync_trusted_peers(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<usize, String> {
    let node = ensure_p2p_started(&state, &app).await?;
    let peer_addrs: Vec<String> = {
        let guard = state.vault.lock().await;
        let vault = guard.as_ref().ok_or("La bóveda está bloqueada")?;
        vault
            .list_peers()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|p| p.endpoint_addr_json)
            .filter(|s| !s.is_empty())
            .collect()
    };

    let mut synced_count = 0usize;
    for addr_json in peer_addrs {
        if node
            .sync_with_addr_json_slot(&addr_json, &state.vault)
            .await
            .is_ok()
        {
            synced_count += 1;
        }
    }
    Ok(synced_count)
}

#[tauri::command]
fn generate_secure_password(options: Option<PasswordOptions>) -> String {
    generate_password(&options.unwrap_or_default())
}

#[tauri::command]
async fn get_sync_status(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<SyncStatus, String> {
    let node = ensure_p2p_started(&state, &app).await?;
    Ok(node.status())
}

#[tauri::command]
async fn get_pairing_payload(
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<PairingPayload, String> {
    let node = ensure_p2p_started(&state, &app).await?;
    let guard = state.vault.lock().await;
    let vault = guard.as_ref().ok_or("Desbloquea la bóveda primero")?;
    let ticket = node
        .create_pairing_ticket(vault)
        .map_err(|e| e.to_string())?;
    let encoded = ticket.encode().map_err(|e| e.to_string())?;
    let qr_svg = ticket.to_qr_svg().map_err(|e| e.to_string())?;
    Ok(PairingPayload {
        ticket: encoded,
        qr_svg,
        node_id: node.node_id(),
        device_name: node.device_name().to_string(),
    })
}

#[tauri::command]
async fn sync_with_ticket(
    ticket_raw: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<SyncResult, String> {
    let ticket = PairingTicket::decode(&ticket_raw).map_err(|e| e.to_string())?;
    let node = ensure_p2p_started(&state, &app).await?;
    node.sync_with_ticket_slot(&ticket, &state.vault)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn bootstrap_from_ticket(
    ticket_raw: String,
    master_password: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<SyncResult, String> {
    let ticket = PairingTicket::decode(&ticket_raw).map_err(|e| e.to_string())?;
    let node = ensure_p2p_started(&state, &app).await?;
    let (vault, result) = node
        .bootstrap_from_ticket(&ticket, &state.vault_path, &master_password)
        .await
        .map_err(|e| e.to_string())?;
    *state.vault.lock().await = Some(vault);
    Ok(result)
}

#[tauri::command]
async fn list_peers(state: State<'_, AppState>) -> Result<Vec<TrustedPeer>, String> {
    let guard = state.vault.lock().await;
    let vault = guard.as_ref().ok_or("La bóveda está bloqueada")?;
    vault.list_peers().map_err(|e| e.to_string())
}

#[tauri::command]
async fn remove_peer(node_id: String, state: State<'_, AppState>) -> Result<(), String> {
    let guard = state.vault.lock().await;
    let vault = guard.as_ref().ok_or("La bóveda está bloqueada")?;
    vault.remove_peer(&node_id).map_err(|e| e.to_string())
}

// ============================================================================
// Encrypted Files Library (N:M Linked to Credentials + On-Demand P2P / Drive)
// ============================================================================

#[tauri::command]
async fn list_files(state: State<'_, AppState>) -> Result<Vec<VaultFile>, String> {
    let guard = state.vault.lock().await;
    let vault = guard.as_ref().ok_or("La bóveda está bloqueada")?;
    vault.list_files().map_err(|e| e.to_string())
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
async fn upload_file_base64(
    name: String,
    mime_type: String,
    data_base64: String,
    linked_entry_ids: Vec<String>,
    tags: Vec<String>,
    notes: String,
    storage_mode: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<VaultFile, String> {
    let plain = BASE64_STD
        .decode(data_base64.trim())
        .map_err(|e| format!("Archivo Base64 inválido: {e}"))?;

    if plain.len() > 25 * 1024 * 1024 {
        return Err("El límite en esta versión es de 25 MB por archivo".into());
    }

    let (mut created, mut drive_cfg, enc_blob_opt) = {
        let mut guard = state.vault.lock().await;
        let vault = guard.as_mut().ok_or("La bóveda está bloqueada")?;
        let file = vault
            .add_file_bytes(
                name,
                mime_type,
                &plain,
                linked_entry_ids,
                tags,
                notes,
                storage_mode,
            )
            .map_err(|e| e.to_string())?;
        let d_cfg = vault.get_drive_config().unwrap_or_default();
        let should_upload = d_cfg.enabled && (file.storage_mode == "p2p+drive" || d_cfg.auto_upload);
        let enc_blob = if should_upload {
            vault.read_encrypted_blob(&file.blob_hash).ok().flatten()
        } else {
            None
        };
        (file, d_cfg, enc_blob)
    };

    if let Some(enc_blob) = enc_blob_opt {
        if drive::upload_encrypted_blob(&mut drive_cfg, &created.blob_hash, &enc_blob)
            .await
            .is_ok()
        {
            let mut guard = state.vault.lock().await;
            if let Some(vault) = guard.as_mut() {
                let _ = vault.mark_file_drive_synced(&created.id, true);
                let _ = vault.set_drive_config(drive_cfg);
                created.drive_synced = true;
            }
        }
    }

    spawn_auto_sync_all_peers(
        state.node_key_path.clone(),
        state.vault.clone(),
        state.p2p.clone(),
        app,
    );
    Ok(created)
}

#[tauri::command]
async fn update_file_meta(
    input: UpdateFileMeta,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<VaultFile, String> {
    let updated = {
        let mut guard = state.vault.lock().await;
        let vault = guard.as_mut().ok_or("La bóveda está bloqueada")?;
        vault.update_file_meta(input).map_err(|e| e.to_string())?
    };
    spawn_auto_sync_all_peers(
        state.node_key_path.clone(),
        state.vault.clone(),
        state.p2p.clone(),
        app,
    );
    Ok(updated)
}

#[tauri::command]
async fn set_entry_linked_files(
    entry_id: String,
    file_ids: Vec<String>,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), String> {
    {
        let mut guard = state.vault.lock().await;
        let vault = guard.as_mut().ok_or("La bóveda está bloqueada")?;
        vault
            .set_entry_linked_files(&entry_id, &file_ids)
            .map_err(|e| e.to_string())?;
    }
    spawn_auto_sync_all_peers(
        state.node_key_path.clone(),
        state.vault.clone(),
        state.p2p.clone(),
        app,
    );
    Ok(())
}

#[tauri::command]
async fn delete_file(
    id: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), String> {
    let (blob_hash_opt, mut drive_cfg) = {
        let mut guard = state.vault.lock().await;
        let vault = guard.as_mut().ok_or("La bóveda está bloqueada")?;
        let hash = vault.get_file(&id).ok().flatten().map(|f| f.blob_hash);
        let d_cfg = vault.get_drive_config().unwrap_or_default();
        vault.delete_file(&id).map_err(|e| e.to_string())?;
        let still_used = hash
            .as_ref()
            .map(|h| vault.list_files().unwrap_or_default().iter().any(|f| &f.blob_hash == h))
            .unwrap_or(false);
        (if still_used { None } else { hash }, d_cfg)
    };

    if let Some(hash) = blob_hash_opt {
        if drive_cfg.enabled {
            let _ = drive::delete_encrypted_blob(&mut drive_cfg, &hash).await;
        }
    }

    spawn_auto_sync_all_peers(
        state.node_key_path.clone(),
        state.vault.clone(),
        state.p2p.clone(),
        app,
    );
    Ok(())
}

/// Ensure encrypted blob is cached locally (fetching on demand from Google Drive or P2P peers).
async fn ensure_blob_local(
    file_id: &str,
    state: &State<'_, AppState>,
    app: &AppHandle,
) -> Result<(), String> {
    let (vault_id, blob_hash, has_local, mut drive_cfg, peer_addrs) = {
        let guard = state.vault.lock().await;
        let vault = guard.as_ref().ok_or("La bóveda está bloqueada")?;
        let file = vault
            .get_file(file_id)
            .map_err(|e| e.to_string())?
            .ok_or("Archivo no encontrado")?;
        let peers: Vec<String> = vault
            .list_peers()
            .unwrap_or_default()
            .into_iter()
            .map(|p| p.endpoint_addr_json)
            .filter(|s| !s.is_empty())
            .collect();
        (
            vault.vault_id().to_string(),
            file.blob_hash,
            file.has_local_blob,
            vault.get_drive_config().unwrap_or_default(),
            peers,
        )
    };

    if has_local {
        return Ok(());
    }

    // 1. Try P2P trusted peers first (zero-server fast lane)
    if !peer_addrs.is_empty() {
        if let Ok(node) = ensure_p2p_started(state, app).await {
            for addr_json in peer_addrs {
                if let Ok(Some(enc_blob)) = node
                    .fetch_blob_from_peer(&addr_json, &vault_id, &blob_hash)
                    .await
                {
                    let guard = state.vault.lock().await;
                    if let Some(vault) = guard.as_ref() {
                        vault
                            .store_encrypted_blob(&blob_hash, &enc_blob)
                            .map_err(|e| e.to_string())?;
                        return Ok(());
                    }
                }
            }
        }
    }

    // 2. Fallback to optional Zero-Knowledge Google Drive (`drive.appdata`) if enabled
    if drive_cfg.enabled {
        if let Ok(Some(enc_blob)) = drive::download_encrypted_blob(&mut drive_cfg, &blob_hash).await
        {
            let mut guard = state.vault.lock().await;
            if let Some(vault) = guard.as_mut() {
                vault
                    .store_encrypted_blob(&blob_hash, &enc_blob)
                    .map_err(|e| e.to_string())?;
                let _ = vault.set_drive_config(drive_cfg);
                return Ok(());
            }
        }
    }

    Err("El archivo cifrado aún no está descargado en este dispositivo. Conecta tu otro dispositivo P2P o activa Google Drive cifrado.".into())
}

#[tauri::command]
async fn fetch_file_blob(
    id: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<VaultFile, String> {
    ensure_blob_local(&id, &state, &app).await?;
    let guard = state.vault.lock().await;
    let vault = guard.as_ref().ok_or("La bóveda está bloqueada")?;
    vault
        .get_file(&id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Archivo no encontrado".to_string())
}

#[tauri::command]
async fn read_file_bytes_base64(
    id: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<String, String> {
    ensure_blob_local(&id, &state, &app).await?;
    let guard = state.vault.lock().await;
    let vault = guard.as_ref().ok_or("La bóveda está bloqueada")?;
    let (_, plain) = vault.decrypt_file_bytes(&id).map_err(|e| e.to_string())?;
    Ok(BASE64_STD.encode(plain))
}

#[tauri::command]
async fn get_drive_config(state: State<'_, AppState>) -> Result<DriveCloudConfig, String> {
    let guard = state.vault.lock().await;
    let vault = guard.as_ref().ok_or("La bóveda está bloqueada")?;
    vault.get_drive_config().map_err(|e| e.to_string())
}

#[tauri::command]
async fn save_drive_config(
    config: DriveCloudConfig,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<(), String> {
    {
        let mut guard = state.vault.lock().await;
        let vault = guard.as_mut().ok_or("La bóveda está bloqueada")?;
        vault.set_drive_config(config).map_err(|e| e.to_string())?;
    }
    spawn_auto_sync_all_peers(
        state.node_key_path.clone(),
        state.vault.clone(),
        state.p2p.clone(),
        app,
    );
    Ok(())
}

#[tauri::command]
async fn test_drive_connection(state: State<'_, AppState>) -> Result<usize, String> {
    let mut cfg = {
        let guard = state.vault.lock().await;
        let vault = guard.as_ref().ok_or("La bóveda está bloqueada")?;
        vault.get_drive_config().map_err(|e| e.to_string())?
    };
    let count = drive::test_connection(&mut cfg).await?;
    let mut guard = state.vault.lock().await;
    if let Some(vault) = guard.as_mut() {
        let _ = vault.set_drive_config(cfg);
    }
    Ok(count)
}

#[tauri::command]
async fn sync_file_to_drive(
    id: String,
    state: State<'_, AppState>,
    app: AppHandle,
) -> Result<VaultFile, String> {
    let (blob_hash, enc_blob, mut drive_cfg) = {
        let guard = state.vault.lock().await;
        let vault = guard.as_ref().ok_or("La bóveda está bloqueada")?;
        let file = vault
            .get_file(&id)
            .map_err(|e| e.to_string())?
            .ok_or("Archivo no encontrado")?;
        let cfg = vault.get_drive_config().map_err(|e| e.to_string())?;
        let blob = vault
            .read_encrypted_blob(&file.blob_hash)
            .map_err(|e| e.to_string())?
            .ok_or("El archivo no está en este dispositivo")?;
        (file.blob_hash, blob, cfg)
    };

    drive::upload_encrypted_blob(&mut drive_cfg, &blob_hash, &enc_blob).await?;

    let updated = {
        let mut guard = state.vault.lock().await;
        let vault = guard.as_mut().ok_or("La bóveda está bloqueada")?;
        vault
            .mark_file_drive_synced(&id, true)
            .map_err(|e| e.to_string())?;
        let _ = vault.set_drive_config(drive_cfg);
        vault
            .get_file(&id)
            .map_err(|e| e.to_string())?
            .ok_or("Archivo no encontrado")?
    };

    spawn_auto_sync_all_peers(
        state.node_key_path.clone(),
        state.vault.clone(),
        state.p2p.clone(),
        app,
    );
    Ok(updated)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app_data_dir");
            let _ = std::fs::create_dir_all(&data_dir);

            let state = AppState {
                vault_path: data_dir.join("nexo.db"),
                node_key_path: data_dir.join("node.key"),
                vault: Arc::new(Mutex::new(None)),
                p2p: Arc::new(Mutex::new(None)),
            };
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_vault_state,
            create_vault,
            unlock_vault,
            lock_vault,
            list_entries,
            create_entry,
            update_entry,
            delete_entry,
            generate_secure_password,
            get_sync_status,
            get_pairing_payload,
            sync_with_ticket,
            sync_trusted_peers,
            bootstrap_from_ticket,
            list_peers,
            remove_peer,
            list_files,
            upload_file_base64,
            update_file_meta,
            set_entry_linked_files,
            delete_file,
            fetch_file_blob,
            read_file_bytes_base64,
            get_drive_config,
            save_drive_config,
            test_drive_connection,
            sync_file_to_drive,
            updater::install_app_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Nexo");
}

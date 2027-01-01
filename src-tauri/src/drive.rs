use std::time::Duration;

use nexo_core::DriveCloudConfig;
use serde::Deserialize;

const DRIVE_FILES_API: &str = "https://www.googleapis.com/drive/v3/files";
const DRIVE_UPLOAD_API: &str = "https://www.googleapis.com/upload/drive/v3/files";
const GOOGLE_TOKEN_API: &str = "https://oauth2.googleapis.com/token";

#[derive(Debug, Deserialize)]
struct DriveFileList {
    #[serde(default)]
    files: Vec<DriveFileRef>,
}

#[derive(Debug, Deserialize)]
struct DriveFileRef {
    id: String,
    #[serde(default)]
    #[allow(dead_code)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct TokenRefreshResp {
    access_token: String,
}

fn build_client() -> Result<reqwest::Client, String> {
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    let _ = rustls::crypto::ring::default_provider().install_default();

    let mut root_store = rustls::RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

    let mut tls_config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("Error inicializando TLS para Drive: {e}"))?
        .with_root_certificates(root_store)
        .with_no_client_auth();
    tls_config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];

    reqwest::Client::builder()
        .tls_backend_preconfigured(tls_config)
        .user_agent("Nexo-DriveCloud/0.3")
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| format!("Error inicializando cliente HTTP de Drive: {e}"))
}

/// Refresh OAuth access token when `refresh_token` and `client_id` are configured.
pub async fn refresh_access_token(cfg: &mut DriveCloudConfig) -> Result<String, String> {
    if cfg.refresh_token.trim().is_empty() || cfg.client_id.trim().is_empty() {
        return Err("No hay refresh_token + client_id configurados para renovar sesión".into());
    }

    let client = build_client()?;
    let mut form_pairs: Vec<(&str, String)> = vec![
        ("client_id", cfg.client_id.trim().to_string()),
        ("refresh_token", cfg.refresh_token.trim().to_string()),
        ("grant_type", "refresh_token".to_string()),
    ];
    if !cfg.client_secret.trim().is_empty() {
        form_pairs.push(("client_secret", cfg.client_secret.trim().to_string()));
    }

    // URL-encode form body manually without needing extra reqwest "form" feature
    let body = form_pairs
        .iter()
        .map(|(k, v)| format!("{k}={}", url_encode(v)))
        .collect::<Vec<_>>()
        .join("&");

    let resp = client
        .post(GOOGLE_TOKEN_API)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .await
        .map_err(|e| format!("No se pudo contactar con Google OAuth: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Error renovando token de Google Drive (HTTP {})",
            resp.status().as_u16()
        ));
    }

    let text = resp
        .text()
        .await
        .map_err(|e| format!("Error leyendo respuesta OAuth: {e}"))?;
    let parsed: TokenRefreshResp =
        serde_json::from_str(&text).map_err(|e| format!("Respuesta OAuth inválida: {e}"))?;
    cfg.access_token = parsed.access_token.clone();
    Ok(parsed.access_token)
}

async fn resolve_token(cfg: &mut DriveCloudConfig) -> Result<String, String> {
    if !cfg.enabled {
        return Err("El conector de Google Drive cifrado está desactivado".into());
    }
    if !cfg.access_token.trim().is_empty() {
        return Ok(cfg.access_token.trim().to_string());
    }
    refresh_access_token(cfg).await
}

/// Test connectivity to the hidden `appDataFolder` scope (`drive.appdata`).
/// Returns the number of encrypted `.nxb` blobs currently stored in `appDataFolder`.
pub async fn test_connection(cfg: &mut DriveCloudConfig) -> Result<usize, String> {
    let client = build_client()?;
    let mut token = resolve_token(cfg).await?;

    let url = format!(
        "{DRIVE_FILES_API}?spaces=appDataFolder&pageSize=100&fields=files(id,name)"
    );
    let mut resp = client
        .get(&url)
        .bearer_auth(&token)
        .send()
        .await
        .map_err(|e| format!("No se pudo conectar con Google Drive: {e}"))?;

    if resp.status().as_u16() == 401 && !cfg.refresh_token.trim().is_empty() {
        token = refresh_access_token(cfg).await?;
        resp = client
            .get(&url)
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|e| format!("No se pudo reconectar con Google Drive: {e}"))?;
    }

    if !resp.status().is_success() {
        return Err(format!(
            "Google Drive rechazó la conexión (HTTP {}). Verifica el token con permiso drive.appdata.",
            resp.status().as_u16()
        ));
    }

    let text = resp
        .text()
        .await
        .map_err(|e| format!("Error leyendo respuesta de Drive: {e}"))?;
    let list: DriveFileList =
        serde_json::from_str(&text).map_err(|e| format!("JSON inválido de Drive: {e}"))?;
    Ok(list.files.len())
}

async fn find_blob_id(
    client: &reqwest::Client,
    token: &str,
    blob_name: &str,
) -> Result<Option<String>, String> {
    let query = format!("name='{blob_name}' and trashed=false");
    let url = format!(
        "{DRIVE_FILES_API}?spaces=appDataFolder&q={}&fields=files(id,name)&pageSize=1",
        url_encode(&query)
    );
    let resp = client
        .get(&url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| format!("Error buscando blob en Drive: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Error buscando en Drive (HTTP {})", resp.status().as_u16()));
    }
    let text = resp
        .text()
        .await
        .map_err(|e| format!("Error leyendo búsqueda de Drive: {e}"))?;
    let list: DriveFileList =
        serde_json::from_str(&text).map_err(|e| format!("JSON inválido: {e}"))?;
    Ok(list.files.into_iter().next().map(|f| f.id))
}

/// Upload an ALREADY-ENCRYPTED `NXB1` blob (`<blob_hash>.nxb`) to Google Drive `appDataFolder`.
/// No real filename, MIME type, or plaintext ever leaves the device.
pub async fn upload_encrypted_blob(
    cfg: &mut DriveCloudConfig,
    blob_hash: &str,
    encrypted_bytes: &[u8],
) -> Result<(), String> {
    let client = build_client()?;
    let mut token = resolve_token(cfg).await?;
    let blob_name = format!("{blob_hash}.nxb");

    // Skip upload if this exact content-addressed blob already exists in appDataFolder
    if let Ok(Some(_)) = find_blob_id(&client, &token, &blob_name).await {
        return Ok(());
    }

    let boundary = "nexo_zero_knowledge_boundary_v1";
    let meta_json = serde_json::json!({
        "name": blob_name,
        "parents": ["appDataFolder"],
    })
    .to_string();

    let mut body = Vec::with_capacity(meta_json.len() + encrypted_bytes.len() + 256);
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta_json}\r\n--{boundary}\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(encrypted_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let url = format!("{DRIVE_UPLOAD_API}?uploadType=multipart");
    let mut resp = client
        .post(&url)
        .bearer_auth(&token)
        .header(
            "Content-Type",
            format!("multipart/related; boundary={boundary}"),
        )
        .body(body.clone())
        .send()
        .await
        .map_err(|e| format!("Error subiendo blob cifrado a Drive: {e}"))?;

    if resp.status().as_u16() == 401 && !cfg.refresh_token.trim().is_empty() {
        token = refresh_access_token(cfg).await?;
        resp = client
            .post(&url)
            .bearer_auth(&token)
            .header(
                "Content-Type",
                format!("multipart/related; boundary={boundary}"),
            )
            .body(body)
            .send()
            .await
            .map_err(|e| format!("Error reintentando subida a Drive: {e}"))?;
    }

    if !resp.status().is_success() {
        return Err(format!(
            "Google Drive rechazó la subida (HTTP {})",
            resp.status().as_u16()
        ));
    }
    Ok(())
}

/// Download an encrypted `NXB1` blob (`<blob_hash>.nxb`) from Google Drive `appDataFolder`.
pub async fn download_encrypted_blob(
    cfg: &mut DriveCloudConfig,
    blob_hash: &str,
) -> Result<Option<Vec<u8>>, String> {
    let client = build_client()?;
    let mut token = resolve_token(cfg).await?;
    let blob_name = format!("{blob_hash}.nxb");

    let file_id = match find_blob_id(&client, &token, &blob_name).await {
        Ok(Some(id)) => id,
        Ok(None) => return Ok(None),
        Err(_) if !cfg.refresh_token.trim().is_empty() => {
            token = refresh_access_token(cfg).await?;
            match find_blob_id(&client, &token, &blob_name).await? {
                Some(id) => id,
                None => return Ok(None),
            }
        }
        Err(e) => return Err(e),
    };

    let url = format!("{DRIVE_FILES_API}/{file_id}?alt=media");
    let resp = client
        .get(&url)
        .bearer_auth(&token)
        .send()
        .await
        .map_err(|e| format!("Error descargando blob desde Drive: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "Error descargando desde Drive (HTTP {})",
            resp.status().as_u16()
        ));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Error leyendo bytes de Drive: {e}"))?;
    Ok(Some(bytes.to_vec()))
}

/// Delete an encrypted blob from `appDataFolder` if present.
pub async fn delete_encrypted_blob(cfg: &mut DriveCloudConfig, blob_hash: &str) -> Result<(), String> {
    let client = build_client()?;
    let token = resolve_token(cfg).await?;
    let blob_name = format!("{blob_hash}.nxb");
    if let Some(file_id) = find_blob_id(&client, &token, &blob_name).await? {
        let url = format!("{DRIVE_FILES_API}/{file_id}");
        let _ = client.delete(&url).bearer_auth(&token).send().await;
    }
    Ok(())
}

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

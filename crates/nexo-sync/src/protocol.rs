use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use nexo_crypto::KdfParams;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const NEXO_ALPN: &[u8] = b"nexo/sync/1";
pub const MAX_FRAME_BYTES: usize = 32 * 1024 * 1024; // 32 MiB safety cap

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("io error: {0}")]
    Io(String),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("base64 error: {0}")]
    Base64(#[from] base64::DecodeError),
    #[error("frame too large: {0} bytes")]
    FrameTooLarge(usize),
}

/// Shareable pairing ticket encoded into a QR code or copyable string.
/// Contains NO secrets — only connection info and KDF salt/params.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairingTicket {
    pub endpoint_addr_json: String,
    pub device_name: String,
    pub vault_id: String,
    pub salt_b64: String,
    pub kdf_params: KdfParams,
}

impl PairingTicket {
    pub fn encode(&self) -> Result<String, ProtocolError> {
        let json = serde_json::to_vec(self)?;
        Ok(format!("nx1:{}", URL_SAFE_NO_PAD.encode(json)))
    }

    pub fn decode(raw: &str) -> Result<Self, ProtocolError> {
        let trimmed = raw.trim();
        let body = trimmed.strip_prefix("nx1:").unwrap_or(trimmed);
        let bytes = URL_SAFE_NO_PAD.decode(body)?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    pub fn to_qr_svg(&self) -> Result<String, ProtocolError> {
        let encoded = self.encode()?;
        let code = qrcode::QrCode::new(encoded.as_bytes())
            .map_err(|e| ProtocolError::Io(e.to_string()))?;
        let svg = code
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(220, 220)
            .dark_color(qrcode::render::svg::Color("#0f172a"))
            .light_color(qrcode::render::svg::Color("#ffffff"))
            .build();
        Ok(svg)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SyncMessage {
    /// Step 1: Initiator announces its vault_id and CRDT VersionVector.
    /// Empty `version_vector` means "I am a brand-new device, send me full encrypted snapshot".
    Hello {
        vault_id: String,
        device_name: String,
        #[serde(default)]
        endpoint_addr_json: String,
        version_vector: Vec<u8>,
    },
    /// Step 2: Responder sends its VersionVector + encrypted CRDT delta/snapshot for Initiator.
    DeltaResponse {
        vault_id: String,
        device_name: String,
        version_vector: Vec<u8>,
        encrypted_payload: Vec<u8>,
    },
    /// Step 3: Initiator sends encrypted CRDT delta missing on Responder.
    DeltaPush {
        encrypted_payload: Vec<u8>,
    },
    /// Step 4: Responder confirms atomic commit to SQLite WAL.
    Ack {
        ok: bool,
        message: String,
    },
    /// On-demand encrypted blob request (lazy P2P file transfer — never bloats CRDT).
    BlobRequest {
        vault_id: String,
        blob_hash: String,
    },
    /// Encrypted `NXB1` blob response (already authenticated with VaultKey).
    BlobResponse {
        found: bool,
        blob_hash: String,
        encrypted_blob: Vec<u8>,
    },
}

pub async fn write_frame<W>(writer: &mut W, msg: &SyncMessage) -> Result<(), ProtocolError>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    use tokio::io::AsyncWriteExt;
    let data = serde_json::to_vec(msg)?;
    if data.len() > MAX_FRAME_BYTES {
        return Err(ProtocolError::FrameTooLarge(data.len()));
    }
    let len = (data.len() as u32).to_be_bytes();
    writer
        .write_all(&len)
        .await
        .map_err(|e| ProtocolError::Io(e.to_string()))?;
    writer
        .write_all(&data)
        .await
        .map_err(|e| ProtocolError::Io(e.to_string()))?;
    writer
        .flush()
        .await
        .map_err(|e| ProtocolError::Io(e.to_string()))?;
    Ok(())
}

pub async fn read_frame<R>(reader: &mut R) -> Result<SyncMessage, ProtocolError>
where
    R: tokio::io::AsyncRead + Unpin,
{
    use tokio::io::AsyncReadExt;
    let mut len_buf = [0u8; 4];
    reader
        .read_exact(&mut len_buf)
        .await
        .map_err(|e| ProtocolError::Io(e.to_string()))?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > MAX_FRAME_BYTES {
        return Err(ProtocolError::FrameTooLarge(len));
    }
    let mut buf = vec![0u8; len];
    reader
        .read_exact(&mut buf)
        .await
        .map_err(|e| ProtocolError::Io(e.to_string()))?;
    Ok(serde_json::from_slice(&buf)?)
}

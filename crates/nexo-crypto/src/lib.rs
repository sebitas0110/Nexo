use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use rand::{rngs::OsRng, Rng, RngCore};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use zeroize::{Zeroize, ZeroizeOnDrop};

const ENVELOPE_VERSION: u8 = 1;
const CHUNK_MAGIC: &[u8; 4] = b"NXB1";
pub const FILE_CHUNK_SIZE: usize = 1024 * 1024; // 1 MiB streaming AEAD chunks
const NONCE_LEN: usize = 24;
const KEY_LEN: usize = 32;
pub const SALT_LEN: usize = 16;

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("key derivation failed: {0}")]
    KdfFailed(String),
    #[error("encryption failed")]
    EncryptionFailed,
    #[error("decryption failed (wrong password or corrupted data)")]
    DecryptionFailed,
    #[error("invalid ciphertext envelope")]
    InvalidEnvelope,
    #[error("io error: {0}")]
    Io(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct KdfParams {
    /// Memory cost in KiB (default: 32_768 = 32 MiB, balanced for PC & mobile)
    pub m_cost_kib: u32,
    /// Time cost / iterations (default: 3)
    pub t_cost: u32,
    /// Parallelism lanes (default: 1)
    pub p_cost: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        Self {
            m_cost_kib: 32_768,
            t_cost: 3,
            p_cost: 1,
        }
    }
}

impl KdfParams {
    /// Lightweight parameters strictly for automated unit tests.
    pub fn fast_for_test() -> Self {
        Self {
            m_cost_kib: 256,
            t_cost: 1,
            p_cost: 1,
        }
    }
}

/// 256-bit symmetric key that automatically zeroes itself from RAM on drop.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct VaultKey([u8; KEY_LEN]);

impl VaultKey {
    pub fn from_bytes(bytes: [u8; KEY_LEN]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }

    /// Derive a 256-bit VaultKey from a master password and salt using Argon2id.
    pub fn derive(
        master_password: &[u8],
        salt: &[u8],
        kdf: KdfParams,
    ) -> Result<Self, CryptoError> {
        let params = Params::new(kdf.m_cost_kib, kdf.t_cost, kdf.p_cost, Some(KEY_LEN))
            .map_err(|e| CryptoError::KdfFailed(e.to_string()))?;
        let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut out = [0u8; KEY_LEN];
        argon2
            .hash_password_into(master_password, salt, &mut out)
            .map_err(|e| CryptoError::KdfFailed(e.to_string()))?;
        Ok(Self(out))
    }

    /// Encrypt plaintext with XChaCha20-Poly1305 and optional Associated Data (AAD).
    /// Output format: `[version: 1B][nonce: 24B][ciphertext + 16B tag]`
    pub fn encrypt(&self, plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let cipher = XChaCha20Poly1305::new((&self.0).into());
        let mut nonce_bytes = [0u8; NONCE_LEN];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = XNonce::from_slice(&nonce_bytes);

        let ciphertext = cipher
            .encrypt(
                nonce,
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| CryptoError::EncryptionFailed)?;

        let mut envelope = Vec::with_capacity(1 + NONCE_LEN + ciphertext.len());
        envelope.push(ENVELOPE_VERSION);
        envelope.extend_from_slice(&nonce_bytes);
        envelope.extend_from_slice(&ciphertext);
        Ok(envelope)
    }

    /// Decrypt an envelope produced by `encrypt`.
    pub fn decrypt(&self, envelope: &[u8], aad: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if envelope.len() < 1 + NONCE_LEN + 16 {
            return Err(CryptoError::InvalidEnvelope);
        }
        if envelope[0] != ENVELOPE_VERSION {
            return Err(CryptoError::InvalidEnvelope);
        }
        let nonce = XNonce::from_slice(&envelope[1..1 + NONCE_LEN]);
        let ciphertext = &envelope[1 + NONCE_LEN..];

        let cipher = XChaCha20Poly1305::new((&self.0).into());
        cipher
            .decrypt(
                nonce,
                Payload {
                    msg: ciphertext,
                    aad,
                },
            )
            .map_err(|_| CryptoError::DecryptionFailed)
    }

    /// Encrypt arbitrary-size bytes in authenticated 1 MiB chunks (`NXB1` format).
    /// Each chunk binds its index and final-chunk flag into the AEAD AAD to prevent
    /// reordering, substitution, or truncation attacks.
    pub fn encrypt_chunked(&self, plaintext: &[u8], aad_prefix: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let chunk_count: u32 = if plaintext.is_empty() {
            1
        } else {
            plaintext
                .len()
                .div_ceil(FILE_CHUNK_SIZE)
                .try_into()
                .map_err(|_| CryptoError::EncryptionFailed)?
        };

        let mut out = Vec::with_capacity(12 + plaintext.len() + (chunk_count as usize) * 48);
        out.extend_from_slice(CHUNK_MAGIC);
        out.extend_from_slice(&(FILE_CHUNK_SIZE as u32).to_be_bytes());
        out.extend_from_slice(&chunk_count.to_be_bytes());

        if plaintext.is_empty() {
            let aad = chunk_aad(aad_prefix, 0, true);
            let enc = self.encrypt(&[], &aad)?;
            out.extend_from_slice(&(enc.len() as u32).to_be_bytes());
            out.extend_from_slice(&enc);
            return Ok(out);
        }

        for (idx, chunk) in plaintext.chunks(FILE_CHUNK_SIZE).enumerate() {
            let is_final = (idx as u32 + 1) == chunk_count;
            let aad = chunk_aad(aad_prefix, idx as u32, is_final);
            let enc = self.encrypt(chunk, &aad)?;
            out.extend_from_slice(&(enc.len() as u32).to_be_bytes());
            out.extend_from_slice(&enc);
        }

        Ok(out)
    }

    /// Decrypt an `NXB1` chunked AEAD payload produced by `encrypt_chunked` or `encrypt_file_chunked`.
    pub fn decrypt_chunked(&self, data: &[u8], aad_prefix: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if data.len() < 12 || &data[0..4] != CHUNK_MAGIC {
            return Err(CryptoError::InvalidEnvelope);
        }
        let chunk_count = u32::from_be_bytes(
            data[8..12]
                .try_into()
                .map_err(|_| CryptoError::InvalidEnvelope)?,
        );
        if chunk_count == 0 {
            return Err(CryptoError::InvalidEnvelope);
        }

        let mut cursor = 12usize;
        let mut out = Vec::new();

        for idx in 0..chunk_count {
            if cursor + 4 > data.len() {
                return Err(CryptoError::InvalidEnvelope);
            }
            let enc_len = u32::from_be_bytes(
                data[cursor..cursor + 4]
                    .try_into()
                    .map_err(|_| CryptoError::InvalidEnvelope)?,
            ) as usize;
            cursor += 4;
            if cursor + enc_len > data.len() {
                return Err(CryptoError::InvalidEnvelope);
            }
            let is_final = idx + 1 == chunk_count;
            let aad = chunk_aad(aad_prefix, idx, is_final);
            let plain = self.decrypt(&data[cursor..cursor + enc_len], &aad)?;
            out.extend_from_slice(&plain);
            cursor += enc_len;
        }

        if cursor != data.len() {
            return Err(CryptoError::InvalidEnvelope);
        }
        Ok(out)
    }

    /// Stream-encrypt a file from disk into `NXB1` chunked format with O(1) RAM usage (~2 MiB).
    /// Returns `(blake3_hex_of_plaintext, original_size_bytes)`.
    pub fn encrypt_file_chunked(
        &self,
        src_path: &std::path::Path,
        dst_path: &std::path::Path,
        aad_prefix: &[u8],
    ) -> Result<(String, u64), CryptoError> {
        use std::io::{BufReader, BufWriter, Read, Write};

        let meta = std::fs::metadata(src_path).map_err(|e| CryptoError::Io(e.to_string()))?;
        let total_size = meta.len();
        let chunk_count: u32 = if total_size == 0 {
            1
        } else {
            total_size
                .div_ceil(FILE_CHUNK_SIZE as u64)
                .try_into()
                .map_err(|_| CryptoError::EncryptionFailed)?
        };

        if let Some(parent) = dst_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| CryptoError::Io(e.to_string()))?;
        }

        let mut reader = BufReader::new(
            std::fs::File::open(src_path).map_err(|e| CryptoError::Io(e.to_string()))?,
        );
        let mut writer = BufWriter::new(
            std::fs::File::create(dst_path).map_err(|e| CryptoError::Io(e.to_string()))?,
        );

        writer
            .write_all(CHUNK_MAGIC)
            .and_then(|_| writer.write_all(&(FILE_CHUNK_SIZE as u32).to_be_bytes()))
            .and_then(|_| writer.write_all(&chunk_count.to_be_bytes()))
            .map_err(|e| CryptoError::Io(e.to_string()))?;

        let mut hasher = blake3::Hasher::new();
        let mut buf = vec![0u8; FILE_CHUNK_SIZE];
        let mut written_size: u64 = 0;

        for idx in 0..chunk_count {
            let mut filled = 0usize;
            while filled < FILE_CHUNK_SIZE {
                let n = reader
                    .read(&mut buf[filled..])
                    .map_err(|e| CryptoError::Io(e.to_string()))?;
                if n == 0 {
                    break;
                }
                filled += n;
            }
            let slice = &buf[..filled];
            hasher.update(slice);
            written_size = written_size.saturating_add(filled as u64);

            let is_final = idx + 1 == chunk_count;
            let aad = chunk_aad(aad_prefix, idx, is_final);
            let enc = self.encrypt(slice, &aad)?;
            writer
                .write_all(&(enc.len() as u32).to_be_bytes())
                .and_then(|_| writer.write_all(&enc))
                .map_err(|e| CryptoError::Io(e.to_string()))?;
        }

        buf.zeroize();
        writer.flush().map_err(|e| CryptoError::Io(e.to_string()))?;
        Ok((hasher.finalize().to_hex().to_string(), written_size))
    }

    /// Stream-decrypt an `NXB1` chunked file to disk with O(1) RAM usage.
    pub fn decrypt_file_chunked(
        &self,
        src_path: &std::path::Path,
        dst_path: &std::path::Path,
        aad_prefix: &[u8],
    ) -> Result<u64, CryptoError> {
        use std::io::{BufReader, BufWriter, Read, Write};

        let mut reader = BufReader::new(
            std::fs::File::open(src_path).map_err(|e| CryptoError::Io(e.to_string()))?,
        );
        let mut header = [0u8; 12];
        reader
            .read_exact(&mut header)
            .map_err(|_| CryptoError::InvalidEnvelope)?;
        if &header[0..4] != CHUNK_MAGIC {
            return Err(CryptoError::InvalidEnvelope);
        }
        let chunk_count = u32::from_be_bytes(
            header[8..12]
                .try_into()
                .map_err(|_| CryptoError::InvalidEnvelope)?,
        );
        if chunk_count == 0 {
            return Err(CryptoError::InvalidEnvelope);
        }

        if let Some(parent) = dst_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| CryptoError::Io(e.to_string()))?;
        }
        let mut writer = BufWriter::new(
            std::fs::File::create(dst_path).map_err(|e| CryptoError::Io(e.to_string()))?,
        );

        let mut total_written: u64 = 0;
        for idx in 0..chunk_count {
            let mut len_buf = [0u8; 4];
            reader
                .read_exact(&mut len_buf)
                .map_err(|_| CryptoError::InvalidEnvelope)?;
            let enc_len = u32::from_be_bytes(len_buf) as usize;
            let mut enc = vec![0u8; enc_len];
            reader
                .read_exact(&mut enc)
                .map_err(|_| CryptoError::InvalidEnvelope)?;

            let is_final = idx + 1 == chunk_count;
            let aad = chunk_aad(aad_prefix, idx, is_final);
            let mut plain = self.decrypt(&enc, &aad)?;
            writer
                .write_all(&plain)
                .map_err(|e| CryptoError::Io(e.to_string()))?;
            total_written = total_written.saturating_add(plain.len() as u64);
            plain.zeroize();
        }

        writer.flush().map_err(|e| CryptoError::Io(e.to_string()))?;
        Ok(total_written)
    }
}

fn chunk_aad(prefix: &[u8], chunk_index: u32, is_final: bool) -> Vec<u8> {
    let mut aad = Vec::with_capacity(prefix.len() + 5);
    aad.extend_from_slice(prefix);
    aad.extend_from_slice(&chunk_index.to_be_bytes());
    aad.push(u8::from(is_final));
    aad
}

/// Cryptographic BLAKE3 content hash (hex-encoded) for blob addressing & deduplication.
pub fn blake3_hex(data: &[u8]) -> String {
    blake3::hash(data).to_hex().to_string()
}

pub fn generate_salt() -> [u8; SALT_LEN] {
    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    salt
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordOptions {
    pub length: usize,
    pub lowercase: bool,
    pub uppercase: bool,
    pub digits: bool,
    pub symbols: bool,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: 20,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
        }
    }
}

/// Cryptographically secure password generator (OsRng, unbiased sampling).
pub fn generate_password(opts: &PasswordOptions) -> String {
    const LOWER: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
    const UPPER: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const DIGITS: &[u8] = b"0123456789";
    const SYMBOLS: &[u8] = b"!@#$%^&*()-_=+[]{}|;:,.<>?";

    let mut sets: Vec<&[u8]> = Vec::new();
    if opts.lowercase {
        sets.push(LOWER);
    }
    if opts.uppercase {
        sets.push(UPPER);
    }
    if opts.digits {
        sets.push(DIGITS);
    }
    if opts.symbols {
        sets.push(SYMBOLS);
    }
    if sets.is_empty() {
        sets.push(LOWER);
        sets.push(DIGITS);
    }

    let length = opts.length.clamp(8, 128);
    let mut pool = Vec::new();
    for s in &sets {
        pool.extend_from_slice(s);
    }

    let mut rng = OsRng;
    let mut chars: Vec<u8> = Vec::with_capacity(length);

    // Guarantee at least one character from each enabled set
    for s in &sets {
        if chars.len() < length {
            let idx = rng.gen_range(0..s.len());
            chars.push(s[idx]);
        }
    }
    while chars.len() < length {
        let idx = rng.gen_range(0..pool.len());
        chars.push(pool[idx]);
    }

    // Fisher-Yates shuffle
    for i in (1..chars.len()).rev() {
        let j = rng.gen_range(0..=i);
        chars.swap(i, j);
    }

    String::from_utf8(chars).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_encrypt_decrypt() {
        let salt = generate_salt();
        let key = VaultKey::derive(b"super-secret-master", &salt, KdfParams::fast_for_test())
            .expect("kdf should succeed");

        let msg = b"my-vault-payload";
        let aad = b"vault:v1";
        let encrypted = key.encrypt(msg, aad).expect("encrypt should succeed");
        assert_ne!(encrypted.as_slice(), msg);

        let decrypted = key.decrypt(&encrypted, aad).expect("decrypt should succeed");
        assert_eq!(decrypted, msg);

        // Wrong AAD must fail
        assert!(key.decrypt(&encrypted, b"wrong-aad").is_err());

        // Wrong password must fail
        let wrong_key =
            VaultKey::derive(b"wrong-password", &salt, KdfParams::fast_for_test()).unwrap();
        assert!(wrong_key.decrypt(&encrypted, aad).is_err());
    }

    #[test]
    fn password_generator_respects_length() {
        let pwd = generate_password(&PasswordOptions {
            length: 24,
            ..Default::default()
        });
        assert_eq!(pwd.len(), 24);
    }

    #[test]
    fn roundtrip_chunked_file_encryption() {
        let salt = generate_salt();
        let key = VaultKey::derive(b"chunk-master", &salt, KdfParams::fast_for_test()).unwrap();

        // > 2 chunks (2.2 MiB) to verify multi-chunk framing & AAD binding
        let data: Vec<u8> = (0..(FILE_CHUNK_SIZE * 2 + 12345))
            .map(|i| (i % 251) as u8)
            .collect();
        let aad = b"nexo:blob:v1";

        let enc = key.encrypt_chunked(&data, aad).unwrap();
        let dec = key.decrypt_chunked(&enc, aad).unwrap();
        assert_eq!(dec, data);

        // Tampering a single byte must fail AEAD verification
        let mut tampered = enc.clone();
        let last = tampered.len() - 5;
        tampered[last] ^= 0xFF;
        assert!(key.decrypt_chunked(&tampered, aad).is_err());

        // Truncating must fail
        assert!(key.decrypt_chunked(&enc[..enc.len() - 10], aad).is_err());
    }
}

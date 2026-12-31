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
}

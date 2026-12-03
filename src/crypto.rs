//! AES-256-GCM encryption of secrets stored in the database (SerpApi keys).
//!
//! Format: `hex(iv):hex(tag):hex(ciphertext)` with a 16-byte IV, kept
//! byte-compatible with values written by the previous Node.js version.

use aes_gcm::aead::consts::U16;
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::aes::Aes256;
use aes_gcm::{AesGcm, Nonce};
use anyhow::{Context as _, Result, anyhow, ensure};
use rand::RngCore;

type Cipher = AesGcm<Aes256, U16>;

const IV_LEN: usize = 16;
const TAG_LEN: usize = 16;

#[derive(Clone)]
pub struct Crypto {
    cipher: Cipher,
}

impl Crypto {
    pub fn new(key: &[u8; 32]) -> Self {
        Self { cipher: Cipher::new(key.into()) }
    }

    pub fn encrypt(&self, plaintext: &str) -> Result<String> {
        let mut iv = [0u8; IV_LEN];
        rand::thread_rng().fill_bytes(&mut iv);

        let sealed = self
            .cipher
            .encrypt(Nonce::from_slice(&iv), plaintext.as_bytes())
            .map_err(|_| anyhow!("encryption failed"))?;
        let (ciphertext, tag) = sealed.split_at(sealed.len() - TAG_LEN);

        Ok(format!("{}:{}:{}", hex::encode(iv), hex::encode(tag), hex::encode(ciphertext)))
    }

    pub fn decrypt(&self, encoded: &str) -> Result<String> {
        let parts: Vec<&str> = encoded.split(':').collect();
        let [iv, tag, ciphertext] = parts[..] else {
            return Err(anyhow!("invalid ciphertext format"));
        };
        let iv = hex::decode(iv).context("invalid IV")?;
        ensure!(iv.len() == IV_LEN, "invalid IV length");

        let mut sealed = hex::decode(ciphertext).context("invalid ciphertext")?;
        sealed.extend(hex::decode(tag).context("invalid auth tag")?);

        let plaintext = self
            .cipher
            .decrypt(Nonce::from_slice(&iv), sealed.as_slice())
            .map_err(|_| anyhow!("decryption failed (wrong key or corrupted value)"))?;
        String::from_utf8(plaintext).context("decrypted value is not UTF-8")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 32] = [
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff, 0x00, 0x11,
        0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff,
    ];

    #[test]
    fn roundtrip() {
        let crypto = Crypto::new(&KEY);
        let encrypted = crypto.encrypt("my-secret").unwrap();
        assert_eq!(encrypted.split(':').count(), 3);
        assert_eq!(crypto.decrypt(&encrypted).unwrap(), "my-secret");
    }

    #[test]
    fn decrypts_values_written_by_node() {
        // Produced by the former `utils/crypto.ts` (node:crypto, aes-256-gcm).
        let from_node = "30531ea23f6d37da9469817444a51113:d7ac079b44df88ba759c44007345f4c6:8ce5a2551cafec074094ebad98e8a7f2612e7229";
        assert_eq!(Crypto::new(&KEY).decrypt(from_node).unwrap(), "serpapi-test-key-123");
    }

    #[test]
    fn rejects_wrong_key_and_bad_format() {
        let encrypted = Crypto::new(&KEY).encrypt("secret").unwrap();
        assert!(Crypto::new(&[1; 32]).decrypt(&encrypted).is_err());
        assert!(Crypto::new(&KEY).decrypt("not-a-ciphertext").is_err());
    }
}

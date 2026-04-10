use aes_gcm::{
    aead::{Aead, AeadCore, KeyInit, OsRng},
    Aes256Gcm, Key, Nonce,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::error::{AppError, Result};

/// 暗号化キー (Drop時に自動ゼロクリア)
#[derive(ZeroizeOnDrop)]
pub struct EncryptionKey([u8; 32]);

impl EncryptionKey {
    pub fn generate() -> Self {
        use rand::RngCore;
        let mut key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut key);
        Self(key)
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self> {
        if bytes.len() != 32 {
            return Err(AppError::Crypto("Key must be 32 bytes".to_string()));
        }
        let mut arr = [0u8; 32];
        arr.copy_from_slice(&bytes);
        Ok(Self(arr))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// AES-256-GCM 暗号化・復号
pub struct ContentCipher {
    cipher: Aes256Gcm,
}

impl ContentCipher {
    pub fn new(key: &EncryptionKey) -> Self {
        let key = Key::<Aes256Gcm>::from_slice(key.as_bytes());
        Self {
            cipher: Aes256Gcm::new(key),
        }
    }

    /// 暗号化: base64(nonce || ciphertext) を返す
    pub fn encrypt(&self, plaintext: &Zeroizing<String>) -> Result<String> {
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let ciphertext = self
            .cipher
            .encrypt(&nonce, plaintext.as_bytes())
            .map_err(|e| AppError::Crypto(e.to_string()))?;

        let mut combined = nonce.to_vec();
        combined.extend_from_slice(&ciphertext);

        Ok(B64.encode(&combined))
    }

    /// 復号: Zeroizingラッパーで返す
    pub fn decrypt(&self, encoded: &str) -> Result<Zeroizing<String>> {
        let mut combined = B64
            .decode(encoded)
            .map_err(|e| AppError::Crypto(e.to_string()))?;

        if combined.len() < 12 {
            return Err(AppError::Crypto("Invalid ciphertext length".to_string()));
        }

        let (nonce_bytes, ciphertext) = combined.split_at(12);
        let nonce = Nonce::from_slice(nonce_bytes);

        let mut plaintext = self
            .cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| AppError::Crypto("Decryption failed".to_string()))?;

        let text =
            String::from_utf8(plaintext.clone()).map_err(|e| AppError::Crypto(e.to_string()))?;

        // バイト列をゼロクリア
        plaintext.zeroize();
        combined.zeroize();

        Ok(Zeroizing::new(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let key = EncryptionKey::generate();
        let cipher = ContentCipher::new(&key);
        let original = Zeroizing::new("Hello, secret world!".to_string());

        let encrypted = cipher.encrypt(&original).unwrap();
        let decrypted = cipher.decrypt(&encrypted).unwrap();

        assert_eq!(*original, *decrypted);
    }

    #[test]
    fn test_decrypt_wrong_key_fails() {
        let key1 = EncryptionKey::generate();
        let key2 = EncryptionKey::generate();
        let cipher1 = ContentCipher::new(&key1);
        let cipher2 = ContentCipher::new(&key2);

        let encrypted = cipher1
            .encrypt(&Zeroizing::new("secret".to_string()))
            .unwrap();
        assert!(cipher2.decrypt(&encrypted).is_err());
    }
}

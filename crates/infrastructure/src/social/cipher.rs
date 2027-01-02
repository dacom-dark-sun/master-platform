use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use master_platform_domain::social::TokenCipherPort;
use master_platform_domain::DomainError;
use rand::RngCore;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use sha2::{Digest, Sha256};

const AAD_CONTEXT: &[u8] = b"master-platform:social-token:v1";

/// Шифрование токенов соцсетей (VK, Instagram, Telegram) на базе AES-256-GCM (`ring::aead`).
/// Ключ выводится через SHA-256 с доменным разделителем от `APP_SECRET_KEY`.
#[derive(Clone)]
pub struct AesGcmTokenCipher {
    key_bytes: [u8; 32],
}

impl AesGcmTokenCipher {
    pub fn from_secret(app_secret: &str) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(b"mp-social-aead-key-v1:");
        hasher.update(app_secret.as_bytes());
        let digest = hasher.finalize();
        let mut key_bytes = [0u8; 32];
        key_bytes.copy_from_slice(&digest);
        Self { key_bytes }
    }

    fn key(&self) -> Result<LessSafeKey, DomainError> {
        let unbound = UnboundKey::new(&AES_256_GCM, &self.key_bytes)
            .map_err(|_| DomainError::Internal("aead key init failed".into()))?;
        Ok(LessSafeKey::new(unbound))
    }
}

impl TokenCipherPort for AesGcmTokenCipher {
    fn encrypt(&self, plaintext: &str) -> Result<String, DomainError> {
        let mut nonce_bytes = [0u8; NONCE_LEN];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::assume_unique_for_key(nonce_bytes);
        let mut in_out = plaintext.as_bytes().to_vec();
        self.key()?
            .seal_in_place_append_tag(nonce, Aad::from(AAD_CONTEXT), &mut in_out)
            .map_err(|_| DomainError::Internal("token encrypt failed".into()))?;
        let mut combined = Vec::with_capacity(NONCE_LEN + in_out.len());
        combined.extend_from_slice(&nonce_bytes);
        combined.extend_from_slice(&in_out);
        Ok(URL_SAFE_NO_PAD.encode(combined))
    }

    fn decrypt(&self, ciphertext: &str) -> Result<String, DomainError> {
        let raw = URL_SAFE_NO_PAD
            .decode(ciphertext)
            .map_err(|_| DomainError::Internal("token base64 decode failed".into()))?;
        if raw.len() <= NONCE_LEN {
            return Err(DomainError::Internal("token ciphertext truncated".into()));
        }
        let mut nonce_bytes = [0u8; NONCE_LEN];
        nonce_bytes.copy_from_slice(&raw[..NONCE_LEN]);
        let nonce = Nonce::assume_unique_for_key(nonce_bytes);
        let mut buf = raw[NONCE_LEN..].to_vec();
        let plain = self
            .key()?
            .open_in_place(nonce, Aad::from(AAD_CONTEXT), &mut buf)
            .map_err(|_| DomainError::Internal("token decrypt auth failed".into()))?;
        String::from_utf8(plain.to_vec())
            .map_err(|_| DomainError::Internal("token utf8 decode failed".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aes_gcm_roundtrip_and_tamper_detection() {
        let cipher = AesGcmTokenCipher::from_secret("super-secret-master-platform-key-32bytes");
        let enc1 = cipher.encrypt("vk1.a.test_token_12345").unwrap();
        let enc2 = cipher.encrypt("vk1.a.test_token_12345").unwrap();
        assert_ne!(enc1, enc2);
        assert_eq!(cipher.decrypt(&enc1).unwrap(), "vk1.a.test_token_12345");
        assert_eq!(cipher.decrypt(&enc2).unwrap(), "vk1.a.test_token_12345");

        let mut tampered = enc1.into_bytes();
        let last = tampered.len() - 1;
        tampered[last] = if tampered[last] == b'A' { b'B' } else { b'A' };
        let tampered_str = String::from_utf8(tampered).unwrap();
        assert!(cipher.decrypt(&tampered_str).is_err());
    }
}

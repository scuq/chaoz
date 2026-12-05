//! The master key of the server and the sealed data on its disk (ADR-027).
//!
//! The master key is 32 bytes from outside the data directory. Each use has a key of its own,
//! derived with HKDF-SHA256, so that the database key never seals a file.

use crate::{Error, Result};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use sha2::Sha256;
use std::path::Path;

/// The length of a key and of the master key, in bytes.
pub const KEY_LEN: usize = 32;
/// The length of the nonce of XChaCha20-Poly1305, in bytes.
const NONCE_LEN: usize = 24;

/// The master key. It is in memory only while the server runs.
#[derive(Clone)]
pub struct MasterKey([u8; KEY_LEN]);

impl MasterKey {
    /// A new random key.
    pub fn generate() -> Result<Self> {
        Ok(Self(random()?))
    }

    /// Reads a key of 64 hexadecimal characters. Space around it is ignored.
    pub fn from_hex(text: &str) -> Result<Self> {
        let bytes = hex::decode(text.trim()).map_err(|_| Error::Key("the master key is not hexadecimal".into()))?;
        let key: [u8; KEY_LEN] =
            bytes.try_into().map_err(|_| Error::Key("the master key must be 32 bytes (64 hexadecimal characters)".into()))?;
        Ok(Self(key))
    }

    /// Reads the key from a file of 64 hexadecimal characters.
    pub fn from_file(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .map_err(|e| Error::Key(format!("cannot read the master key file {}: {e}", path.display())))?;
        Self::from_hex(&text)
    }

    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    /// The key for one use, for example "database" or "tls".
    pub fn derive(&self, label: &str) -> [u8; KEY_LEN] {
        let hk = Hkdf::<Sha256>::new(Some(b"chaoz-server v1"), &self.0);
        let mut out = [0u8; KEY_LEN];
        hk.expand(label.as_bytes(), &mut out).expect("32 bytes is a valid HKDF-SHA256 output length");
        out
    }
}

/// Random bytes from the system.
pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut out = [0u8; N];
    getrandom::fill(&mut out).map_err(|e| Error::Key(format!("no random bytes from the system: {e}")))?;
    Ok(out)
}

/// Seals data with XChaCha20-Poly1305. The result is the nonce, then the sealed bytes.
pub fn seal(key: &[u8; KEY_LEN], plain: &[u8]) -> Result<Vec<u8>> {
    let nonce: [u8; NONCE_LEN] = random()?;
    let cipher = XChaCha20Poly1305::new(&Key::from(*key));
    let sealed = cipher.encrypt(&XNonce::from(nonce), plain).map_err(|_| Error::Key("cannot seal the data".into()))?;
    let mut out = nonce.to_vec();
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Opens sealed data. A wrong key or a changed byte gives an error.
pub fn open(key: &[u8; KEY_LEN], sealed: &[u8]) -> Result<Vec<u8>> {
    if sealed.len() < NONCE_LEN {
        return Err(Error::Key("the sealed data is too short".into()));
    }
    let (nonce, body) = sealed.split_at(NONCE_LEN);
    let nonce: [u8; NONCE_LEN] = nonce.try_into().expect("the length was checked");
    let cipher = XChaCha20Poly1305::new(&Key::from(*key));
    cipher.decrypt(&XNonce::from(nonce), body).map_err(|_| Error::Key("cannot open the sealed data: wrong key or changed data".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_data_opens_only_with_its_key() {
        let key = MasterKey::generate().unwrap();
        let k = key.derive("test");
        let sealed = seal(&k, b"plain text").unwrap();
        assert!(!sealed.windows(10).any(|w| w == b"plain text"));
        assert_eq!(open(&k, &sealed).unwrap(), b"plain text");
        assert!(open(&key.derive("other"), &sealed).is_err());
        let mut changed = sealed.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(open(&k, &changed).is_err());
        assert_eq!(MasterKey::from_hex(&key.to_hex()).unwrap().derive("test"), k);
        assert!(MasterKey::from_hex("abcd").is_err());
    }
}

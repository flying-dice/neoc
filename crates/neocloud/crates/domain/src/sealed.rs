//! Secrets at rest: ChaCha20-Poly1305 under a key derived from `NEOCLOUD_CLUSTER_KEY`, a fresh random nonce per
//! value. Without a cluster key, values are stored marked as plaintext and the node warns at startup.

use crate::token::{hex, random_bytes, unhex};
use chacha20poly1305::{
    ChaCha20Poly1305, KeyInit,
    aead::{Aead, Nonce},
};
use sha2::{Digest, Sha256};

pub struct Sealer(Option<ChaCha20Poly1305>);

const SEALED: &str = "v1:";
const PLAIN: &str = "plain:";

impl Sealer {
    pub fn new(cluster_key: Option<&str>) -> anyhow::Result<Self> {
        Ok(Self(match cluster_key {
            Some(key) => Some(
                ChaCha20Poly1305::new_from_slice(&Sha256::digest(key.as_bytes()))
                    .map_err(|_| anyhow::anyhow!("could not derive the cluster key"))?,
            ),
            None => None,
        }))
    }

    pub fn is_encrypting(&self) -> bool {
        self.0.is_some()
    }

    pub fn seal(&self, value: &str) -> anyhow::Result<String> {
        let Some(cipher) = &self.0 else { return Ok(format!("{PLAIN}{value}")) };
        let nonce = random_bytes(12)?;
        let nonce_value = Nonce::<ChaCha20Poly1305>::try_from(&nonce[..])
            .map_err(|_| anyhow::anyhow!("bad nonce length"))?;
        let sealed = cipher
            .encrypt(&nonce_value, value.as_bytes())
            .map_err(|_| anyhow::anyhow!("encryption failed"))?;
        let mut bytes = nonce;
        bytes.extend_from_slice(&sealed);
        Ok(format!("{SEALED}{}", hex(&bytes)))
    }

    pub fn open(&self, stored: &str) -> anyhow::Result<String> {
        if let Some(plain) = stored.strip_prefix(PLAIN) {
            return Ok(plain.to_owned());
        }
        // a value written before secrets were sealed (no prefix) is plaintext
        let Some(encoded) = stored.strip_prefix(SEALED) else { return Ok(stored.to_owned()) };
        let cipher = self.0.as_ref().ok_or_else(|| {
            anyhow::anyhow!("a secret is encrypted but this node has no NEOCLOUD_CLUSTER_KEY")
        })?;
        let bytes = unhex(encoded).ok_or_else(|| anyhow::anyhow!("a secret is corrupt"))?;
        if bytes.len() < 12 {
            anyhow::bail!("a secret is corrupt");
        }
        let (nonce, sealed) = bytes.split_at(12);
        let nonce =
            Nonce::<ChaCha20Poly1305>::try_from(nonce).map_err(|_| anyhow::anyhow!("bad nonce length"))?;
        let plain = cipher.decrypt(&nonce, sealed).map_err(|_| {
            anyhow::anyhow!("a secret did not decrypt: the cluster key differs from the one that sealed it")
        })?;
        Ok(String::from_utf8(plain)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_secrets_round_trip_and_need_the_same_key() {
        let sealer = Sealer::new(Some("cluster key")).unwrap();
        let stored = sealer.seal("s3cret").unwrap();
        assert!(stored.starts_with("v1:") && !stored.contains("s3cret"));
        assert_eq!(sealer.open(&stored).unwrap(), "s3cret");
        assert!(Sealer::new(Some("another key")).unwrap().open(&stored).is_err());
        assert_eq!(Sealer::new(None).unwrap().open("plain:x").unwrap(), "x");
    }
}

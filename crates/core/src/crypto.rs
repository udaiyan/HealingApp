use base64::{engine::general_purpose::STANDARD, Engine as _};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::RngCore;
use sha2::{Digest, Sha256};

use crate::{CoreError, Result};

pub fn sha256_bytes(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub fn sha256_file(path: &std::path::Path) -> Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(sha256_bytes(&bytes))
}

/// Generates a fresh Ed25519 signing key. Avoids depending on the exact
/// `rand_core` version that `SigningKey::generate` requires.
pub fn generate_keypair() -> SigningKey {
    let mut seed = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut seed);
    SigningKey::from_bytes(&seed)
}

pub fn public_key_b64(key: &SigningKey) -> String {
    STANDARD.encode(key.verifying_key().to_bytes())
}

pub fn seed_b64(key: &SigningKey) -> String {
    STANDARD.encode(key.to_bytes())
}

pub fn key_from_seed_b64(seed: &str) -> Result<SigningKey> {
    let raw = STANDARD
        .decode(seed)
        .map_err(|e| CoreError::Crypto(format!("bad seed: {e}")))?;
    let arr: [u8; 32] = raw
        .as_slice()
        .try_into()
        .map_err(|_| CoreError::Crypto("seed must be 32 bytes".into()))?;
    Ok(SigningKey::from_bytes(&arr))
}

pub fn sign_b64(key: &SigningKey, bytes: &[u8]) -> String {
    STANDARD.encode(key.sign(bytes).to_bytes())
}

pub fn verify_b64(public_key_b64: &str, bytes: &[u8], signature_b64: &str) -> Result<()> {
    let pk_raw = STANDARD
        .decode(public_key_b64)
        .map_err(|e| CoreError::Crypto(format!("bad public key: {e}")))?;
    let pk_arr: [u8; 32] = pk_raw
        .as_slice()
        .try_into()
        .map_err(|_| CoreError::Crypto("public key must be 32 bytes".into()))?;
    let vk = VerifyingKey::from_bytes(&pk_arr)
        .map_err(|e| CoreError::Crypto(format!("bad public key: {e}")))?;

    let sig_raw = STANDARD
        .decode(signature_b64)
        .map_err(|e| CoreError::Crypto(format!("bad signature: {e}")))?;
    let signature = Signature::from_slice(&sig_raw)
        .map_err(|e| CoreError::Crypto(format!("bad signature: {e}")))?;

    vk.verify(bytes, &signature)
        .map_err(|e| CoreError::Crypto(format!("signature does not match: {e}")))
}

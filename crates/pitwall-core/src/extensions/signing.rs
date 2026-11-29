//! Pitwall signing format v1. Standard Ed25519 signatures cover
//! `b"Pitwall signature v1\0" || purpose || b"\0" || message`.
//!
//! Public keys are `pwp1:` followed by canonical standard base64 of 32 bytes.
//! Signature JSON (<=2048 bytes; unknown/duplicate fields rejected):
//! `{format:"pitwall-signature",version:1,purpose:"package|index|blocked|review",
//! publicKey:"pwp1:...",signature:"<base64 64 bytes>"}`.
//!
//! Encrypted key JSON (<=4096 bytes): `{format:"pitwall-secret-key",version:1,
//! kdf:"pbkdf2-hmac-sha256",iterations:600000,cipher:"aes-256-gcm",
//! salt:"<base64 16 bytes>",nonce:"<base64 12 bytes>",publicKey:"pwp1:...",
//! ciphertext:"<base64 PKCS8-v2 ciphertext followed by 16-byte tag>"}`.
//! AEAD AAD is `b"Pitwall encrypted signing key v1\0" || raw_public_key`.
//! Algorithms/iterations/version are fixed and checked before deriving a key.
//! No key or signature from a previous format is accepted.
use base64::{engine::general_purpose::STANDARD, Engine as _};
use ring::{aead, pbkdf2, rand::{SecureRandom, SystemRandom}, signature::{self, Ed25519KeyPair, KeyPair}};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::num::NonZeroU32;
use zeroize::Zeroizing;

pub const MAX_SIGNATURE_BYTES: usize = 2048;
pub const MAX_KEY_BYTES: usize = 4096;
pub const MAX_MESSAGE_BYTES: usize = 50 << 20;
const MAX_PKCS8_BYTES: usize = 256;
const ITERATIONS: u32 = 600_000;
const KEY_AAD: &[u8] = b"Pitwall encrypted signing key v1\0";

/// Separate signing capabilities: identical bytes cannot cross these contexts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Purpose { Package, Index, Blocked, Review }
impl Purpose {
    fn word(self) -> &'static str { match self { Self::Package => "package", Self::Index => "index", Self::Blocked => "blocked", Self::Review => "review" } }
}

/// PKCS8 is wiped on drop. No Debug, serialization or raw-key getter.
/// Temporary ring key objects retain ring's own memory-management behavior.
pub struct SecretKey(Zeroizing<Vec<u8>>);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Signature {
    format: String, version: u32, purpose: Purpose, public_key: String, signature: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Encrypted {
    format: String, version: u32, kdf: String, iterations: u32, cipher: String,
    salt: String, nonce: String, public_key: String, ciphertext: String,
}

pub fn generate() -> Result<SecretKey, String> {
    let document = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| "Could not generate a signing key.".to_string())?;
    secret(document.as_ref().to_vec())
}
fn secret(bytes: Vec<u8>) -> Result<SecretKey, String> {
    let bytes = Zeroizing::new(bytes);
    if bytes.len() > MAX_PKCS8_BYTES || Ed25519KeyPair::from_pkcs8(&bytes).is_err() { return Err("Invalid Ed25519 signing key.".into()); }
    Ok(SecretKey(bytes))
}
pub fn public_key(key: &SecretKey) -> String {
    let pair = Ed25519KeyPair::from_pkcs8(&key.0).expect("SecretKey holds validated PKCS8");
    format!("pwp1:{}", STANDARD.encode(pair.public_key().as_ref()))
}
fn decode<const N: usize>(text: &str) -> Result<[u8; N], String> {
    if text.len() != N.div_ceil(3) * 4 { return Err("Invalid signing field length.".into()); }
    let bytes = STANDARD.decode(text).map_err(|_| "Invalid signing base64.".to_string())?;
    if STANDARD.encode(&bytes) != text { return Err("Noncanonical signing base64.".into()); }
    bytes.try_into().map_err(|_| "Invalid signing field length.".into())
}
fn public_bytes(text: &str) -> Result<[u8; 32], String> {
    if text.len() > 64 { return Err("Invalid Pitwall public key.".into()); }
    decode(text.strip_prefix("pwp1:").ok_or("Expected a pwp1: Pitwall public key.")?)
}
pub fn key_id(public: &str) -> Result<String, String> {
    Ok(Sha256::digest(public_bytes(public)?).iter().map(|b| format!("{b:02x}")).collect())
}
fn password_ok(password: &str) -> Result<(), String> {
    if password.is_empty() || password.len() > 4096 { return Err("Signing password must contain 1 to 4096 UTF-8 bytes.".into()); }
    Ok(())
}
fn encryption_key(password: &str, salt: &[u8; 16]) -> Result<aead::LessSafeKey, String> {
    let mut key = Zeroizing::new([0u8; 32]);
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256, NonZeroU32::new(ITERATIONS).unwrap(), salt, password.as_bytes(), key.as_mut());
    aead::UnboundKey::new(&aead::AES_256_GCM, key.as_ref()).map(aead::LessSafeKey::new).map_err(|_| "Could not create key encryption.".into())
}
fn aad(public: &[u8; 32]) -> Vec<u8> { [KEY_AAD, public].concat() }
pub fn encrypt_key(key: &SecretKey, password: &str) -> Result<String, String> {
    password_ok(password)?;
    let (mut salt, mut nonce) = ([0u8; 16], [0u8; 12]);
    let rng = SystemRandom::new();
    rng.fill(&mut salt).and_then(|()| rng.fill(&mut nonce)).map_err(|_| "Could not generate key encryption randomness.".to_string())?;
    let public = public_key(key);
    let mut ciphertext = Zeroizing::new(key.0.to_vec());
    encryption_key(password, &salt)?.seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(nonce), aead::Aad::from(aad(&public_bytes(&public)?)), &mut *ciphertext).map_err(|_| "Could not encrypt signing key.".to_string())?;
    serde_json::to_string(&Encrypted {format:"pitwall-secret-key".into(), version:1, kdf:"pbkdf2-hmac-sha256".into(), iterations:ITERATIONS, cipher:"aes-256-gcm".into(), salt:STANDARD.encode(salt), nonce:STANDARD.encode(nonce), public_key:public, ciphertext:STANDARD.encode(&*ciphertext)}).map_err(|_| "Could not encode encrypted key.".into())
}
pub fn decrypt_key(text: &str, password: &str) -> Result<SecretKey, String> {
    password_ok(password)?;
    if text.len() > MAX_KEY_BYTES { return Err("Encrypted signing key is too large.".into()); }
    let envelope: Encrypted = serde_json::from_str(text).map_err(|_| "Invalid encrypted Pitwall signing key.".to_string())?;
    if envelope.format != "pitwall-secret-key" || envelope.version != 1 || envelope.kdf != "pbkdf2-hmac-sha256" || envelope.iterations != ITERATIONS || envelope.cipher != "aes-256-gcm" { return Err("Unsupported encrypted signing key format.".into()); }
    let salt = decode::<16>(&envelope.salt)?;
    let nonce = decode::<12>(&envelope.nonce)?;
    let public = public_bytes(&envelope.public_key)?;
    if envelope.ciphertext.len() > (MAX_PKCS8_BYTES + aead::MAX_TAG_LEN).div_ceil(3) * 4 { return Err("Encrypted key payload is too large.".into()); }
    let mut bytes = Zeroizing::new(STANDARD.decode(&envelope.ciphertext).map_err(|_| "Invalid encrypted key payload.".to_string())?);
    if bytes.len() <= aead::AES_256_GCM.tag_len() || STANDARD.encode(&*bytes) != envelope.ciphertext { return Err("Invalid encrypted key payload.".into()); }
    let plaintext = encryption_key(password, &salt)?.open_in_place(aead::Nonce::assume_unique_for_key(nonce), aead::Aad::from(aad(&public)), &mut bytes).map_err(|_| "Wrong signing password or damaged encrypted key.".to_string())?;
    let key = secret(plaintext.to_vec())?;
    if public_bytes(&public_key(&key))? != public { return Err("Encrypted key's public key does not match.".into()); }
    Ok(key)
}
fn message(purpose: Purpose, bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() > MAX_MESSAGE_BYTES { return Err("Signing message is larger than 50 MiB.".into()); }
    let mut out = Vec::with_capacity(bytes.len() + 64);
    out.extend_from_slice(b"Pitwall signature v1\0"); out.extend_from_slice(purpose.word().as_bytes()); out.push(0); out.extend_from_slice(bytes);
    Ok(out)
}
pub fn sign(key: &SecretKey, purpose: Purpose, bytes: &[u8]) -> Result<String, String> {
    let pair = Ed25519KeyPair::from_pkcs8(&key.0).map_err(|_| "Invalid signing key.".to_string())?;
    serde_json::to_string(&Signature {format:"pitwall-signature".into(), version:1, purpose, public_key:public_key(key), signature:STANDARD.encode(pair.sign(&message(purpose, bytes)?).as_ref())}).map_err(|_| "Could not encode signature.".into())
}
/// Only packages may introduce an embedded key. All catalog/review use needs
/// an explicitly pinned public key, never trust derived from the envelope.
pub fn verify(purpose: Purpose, bytes: &[u8], text: &str, pinned: Option<&str>) -> Result<String, String> {
    if text.len() > MAX_SIGNATURE_BYTES { return Err("Pitwall signature is too large.".into()); }
    let envelope: Signature = serde_json::from_str(text).map_err(|_| "Invalid Pitwall signature.".to_string())?;
    if envelope.format != "pitwall-signature" || envelope.version != 1 || envelope.purpose != purpose { return Err("Wrong Pitwall signature format or purpose.".into()); }
    let public = public_bytes(&envelope.public_key)?;
    match pinned {
        Some(key) if public_bytes(key)? != public => return Err("Signature is not by the pinned key.".into()),
        None if purpose != Purpose::Package => return Err("A pinned key is required for this signature purpose.".into()),
        _ => {}
    }
    let signature = decode::<64>(&envelope.signature)?;
    signature::UnparsedPublicKey::new(&signature::ED25519, public).verify(&message(purpose, bytes)?, &signature).map_err(|_| "Signature does not match the signed bytes.".to_string())?;
    Ok(format!("pwp1:{}", STANDARD.encode(public)))
}

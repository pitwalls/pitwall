//! Pitwall signing format v1.
//! API references: https://docs.rs/ring/0.17.14/ring/signature/struct.Ed25519KeyPair.html
//! https://docs.rs/ring/0.17.14/ring/pbkdf2/index.html
//! https://docs.rs/ring/0.17.14/ring/aead/struct.LessSafeKey.html
//! Standard Ed25519 signatures cover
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
    if bytes.len() <= aead::AES_256_GCM.tag_len() || bytes.len() > MAX_PKCS8_BYTES + aead::AES_256_GCM.tag_len() || STANDARD.encode(&*bytes) != envelope.ciphertext { return Err("Invalid encrypted key payload.".into()); }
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
    verify_bytes(&public, &message(purpose, bytes)?, &signature)?;
    Ok(format!("pwp1:{}", STANDARD.encode(public)))
}

fn verify_bytes(public: &[u8; 32], message: &[u8], signature: &[u8; 64]) -> Result<(), String> {
    signature::UnparsedPublicKey::new(&signature::ED25519, public).verify(message, signature).map_err(|_| "Signature does not match the signed bytes.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    fn changed(text: &str, field: &str, value: Value) -> String {
        let mut document: Value = serde_json::from_str(text).unwrap(); document[field] = value; document.to_string()
    }
    fn hex<const N: usize>(text: &str) -> [u8; N] {
        assert_eq!(text.len(),N*2);
        let bytes: Vec<u8> = text.as_bytes().as_chunks::<2>().0.iter().map(|s| u8::from_str_radix(std::str::from_utf8(s).unwrap(), 16).unwrap()).collect();
        bytes.try_into().unwrap()
    }
    #[test]
    fn standard_rfc8032_vector_and_exact_domain_framing() {
        // https://www.rfc-editor.org/rfc/rfc8032#section-7.1 test 1: independently specified public key,
        // empty message and signature, rather than our own sign/verify pair.
        let public = hex::<32>("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
        let signature = hex::<64>("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b");
        verify_bytes(&public, b"", &signature).unwrap();
        assert!(verify_bytes(&public, b"changed", &signature).is_err());
        assert_eq!(message(Purpose::Package, b"payload").unwrap(), b"Pitwall signature v1\0package\0payload");
        // A standard raw signature cannot be smuggled into Pitwall's domain.
        let envelope = json!({"format":"pitwall-signature","version":1,"purpose":"package","publicKey":format!("pwp1:{}",STANDARD.encode(public)),"signature":STANDARD.encode(signature)}).to_string();
        assert!(verify(Purpose::Package,b"",&envelope,None).is_err());
    }
    #[test]
    fn fixed_framed_signature_matches_independent_openssl_reference() {
        // Published RFC 8032 test seed, encoded as PKCS8 v2 with its public
        // key (RFC 8410). Never a production secret. Independent reference:
        // Python cryptography45 Ed25519PrivateKey.from_private_bytes(seed)
        // .sign(b"Pitwall signature v1\0package\0fixture-package").
        // https://cryptography.io/en/latest/hazmat/primitives/asymmetric/ed25519/
        let mut pkcs8 = hex::<16>("3051020101300506032b657004220420").to_vec();
        pkcs8.extend_from_slice(&hex::<32>("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60"));
        pkcs8.extend_from_slice(&[0x81,0x21,0]);
        pkcs8.extend_from_slice(&hex::<32>("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"));
        let key = secret(pkcs8).unwrap();
        let expected = r#"{"format":"pitwall-signature","version":1,"purpose":"package","publicKey":"pwp1:11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=","signature":"n8o2tRsuNNejOH6HJjnsWK9Lm1TDHZC+AartMrjMPUtVYH2b+PEIAwEq4aPrMfmP33We2E8Xlp9P44lQcPiJAw=="}"#;
        assert_eq!(sign(&key,Purpose::Package,b"fixture-package").unwrap(),expected);
        assert_eq!(verify(Purpose::Package,b"fixture-package",expected,None).unwrap(),public_key(&key));
        assert_eq!(key_id(&public_key(&key)).unwrap(),"21fe31dfa154a261626bf854046fd2271b7bed4b6abe45aa58877ef47f9721b9");
    }
    #[test]
    fn purposes_require_pins_and_cannot_be_relabelled() {
        let key = generate().unwrap(); let public = public_key(&key); let other = public_key(&generate().unwrap());
        let purposes = [Purpose::Package,Purpose::Index,Purpose::Blocked,Purpose::Review];
        for purpose in purposes {
            let signature = sign(&key,purpose,b"same bytes").unwrap();
            assert_eq!(verify(purpose,b"same bytes",&signature,Some(&public)).unwrap(),public);
            assert!(verify(purpose,b"changed bytes",&signature,Some(&public)).is_err());
            assert!(verify(purpose,b"same bytes",&signature,Some(&other)).is_err());
            assert_eq!(verify(purpose,b"same bytes",&signature,None).is_ok(),purpose == Purpose::Package);
            for target in purposes.into_iter().filter(|p| *p != purpose) {
                assert!(verify(target,b"same bytes",&signature,Some(&public)).is_err());
                let relabelled = changed(&signature,"purpose",json!(target));
                assert!(verify(target,b"same bytes",&relabelled,Some(&public)).is_err());
            }
        }
        let id = key_id(&public).unwrap(); assert_eq!(id.len(),64); assert!(id.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)));
        assert_ne!(id,key_id(&other).unwrap());
    }
    #[test]
    fn signatures_reject_unknown_duplicate_noncanonical_and_oversized_fields() {
        let key = generate().unwrap(); let signature = sign(&key,Purpose::Package,b"bytes").unwrap();
        for (field,value) in [("extra",json!(true)),("format",json!("other")),("version",json!(2)),("version",json!(1.0)),("publicKey",json!(format!(" {}",public_key(&key)))),("signature",json!(STANDARD.encode([0u8;63])))] {
            assert!(verify(Purpose::Package,b"bytes",&changed(&signature,field,value),None).is_err(),"{field}");
        }
        let duplicated = signature.replacen('{',"{\"version\":1,",1);
        assert!(verify(Purpose::Package,b"bytes",&duplicated,None).is_err());
        assert!(verify(Purpose::Package,b"bytes",&" ".repeat(MAX_SIGNATURE_BYTES+1),None).is_err());
        assert!(verify(Purpose::Package,b"bytes",&format!("{signature}{{}}"),None).is_err());
        assert!(key_id(&format!("{} ",public_key(&key))).is_err());
        let too_large = vec![0; MAX_MESSAGE_BYTES+1];
        assert!(sign(&key,Purpose::Package,&too_large).is_err());
        assert!(verify(Purpose::Package,&too_large,&signature,None).is_err());
    }
    #[test]
    fn encrypted_keys_use_fresh_salt_nonce_and_correct_password() {
        let key = generate().unwrap();
        assert!(encrypt_key(&key,"").is_err()); assert!(encrypt_key(&key,&"x".repeat(4097)).is_err());
        let first = encrypt_key(&key,"fixture password").unwrap(); let second = encrypt_key(&key,"fixture password").unwrap();
        let a: Value = serde_json::from_str(&first).unwrap(); let b: Value = serde_json::from_str(&second).unwrap();
        assert_ne!(a["salt"],b["salt"]); assert_ne!(a["nonce"],b["nonce"]); assert_ne!(a["ciphertext"],b["ciphertext"]);
        assert_eq!(a["iterations"],600000);
        let opened = decrypt_key(&first,"fixture password").unwrap(); assert_eq!(public_key(&opened),public_key(&key));
        let signature = sign(&opened,Purpose::Package,b"after decrypt").unwrap(); verify(Purpose::Package,b"after decrypt",&signature,Some(&public_key(&key))).unwrap();
        assert!(decrypt_key(&first,"wrong fixture password").is_err());
        assert!(!first.contains(&STANDARD.encode(&*key.0)),"no raw private PKCS8 in key file");
    }
    #[test]
    fn encrypted_keys_authenticate_ciphertext_nonce_salt_and_public_key() {
        let key = generate().unwrap(); let envelope = encrypt_key(&key,"fixture password").unwrap();
        let document: Value = serde_json::from_str(&envelope).unwrap();
        for field in ["ciphertext","nonce","salt"] {
            let mut bytes = STANDARD.decode(document[field].as_str().unwrap()).unwrap(); bytes[0] ^= 1;
            assert!(decrypt_key(&changed(&envelope,field,json!(STANDARD.encode(bytes))),"fixture password").is_err(),"{field}");
        }
        let other = public_key(&generate().unwrap());
        assert!(decrypt_key(&changed(&envelope,"publicKey",json!(other)),"fixture password").is_err());
    }
    #[test]
    fn encrypted_key_headers_are_strict_bounded_and_do_not_select_kdf_work() {
        let key = generate().unwrap(); let envelope = encrypt_key(&key,"fixture password").unwrap();
        for (field,value) in [("version",json!(2)),("format",json!("unknown")),("kdf",json!("scrypt")),("iterations",json!(1)),("iterations",json!(u32::MAX)),("cipher",json!("other")),("salt",json!("a".repeat(128))),("nonce",json!(STANDARD.encode([0u8;13]))),("ciphertext",json!("a".repeat(1024))),("publicKey",json!(format!("{} ",public_key(&key)))),("extra",json!(null))] {
            assert!(decrypt_key(&changed(&envelope,field,value),"fixture password").is_err(),"{field}");
        }
        assert!(decrypt_key(&" ".repeat(MAX_KEY_BYTES+1),"fixture password").is_err());
        assert!(decrypt_key(&envelope.replacen('{',"{\"version\":1,",1),"fixture password").is_err());
        assert!(decrypt_key(&format!("{envelope}{{}}"),"fixture password").is_err());
    }
}

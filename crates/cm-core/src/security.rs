#![allow(deprecated)]
//! Cryptographic primitives: scrypt password hashing, HMAC-SHA256 session auth,
//! UDP discovery tags, and self-signed TLS 1.2/1.3 certificates (using rustls + ring).

use anyhow::{anyhow, Context, Result};
use hmac::{Hmac, Mac};
use rand::Rng;
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair, SanType};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, ServerConfig, SignatureScheme};
use scrypt::{scrypt, Params};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::BufReader;
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::{Arc, Mutex};
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

pub const SCRYPT_LOG_N: u8 = 14; // N = 2^14 = 16384 (matches Python hashlib.scrypt)
pub const SCRYPT_R: u32 = 8;
pub const SCRYPT_P: u32 = 1;
pub const SCRYPT_DKLEN: usize = 32;

/// Hash a password using scrypt with a random 16-byte salt.
/// Output format matches Python: `scrypt$<salt_hex>$<derived_hex>`.
pub fn hash_password(password: &str) -> Result<String> {
    if password.is_empty() {
        return Err(anyhow!("Пароль не может быть пустым"));
    }
    let mut salt = [0u8; 16];
    rand::thread_rng().fill(&mut salt);
    let mut derived = [0u8; SCRYPT_DKLEN];
    let params = Params::new(SCRYPT_LOG_N, SCRYPT_R, SCRYPT_P, SCRYPT_DKLEN)
        .map_err(|e| anyhow!("scrypt params error: {e}"))?;
    scrypt(password.as_bytes(), &salt, &params, &mut derived)
        .map_err(|e| anyhow!("scrypt derive error: {e}"))?;
    Ok(format!("scrypt${}${}", hex::encode(salt), hex::encode(derived)))
}

/// Verify a plaintext password against a stored `scrypt$salt$hash` string in constant time.
pub fn verify_password(password: &str, stored_hash: &str) -> bool {
    if password.is_empty() || stored_hash.is_empty() {
        return false;
    }
    let parts: Vec<&str> = stored_hash.split('$').collect();
    if parts.len() != 3 || parts[0] != "scrypt" {
        return false;
    }
    let Ok(salt) = hex::decode(parts[1]) else {
        return false;
    };
    let Ok(expected) = hex::decode(parts[2]) else {
        return false;
    };
    if expected.is_empty() {
        return false;
    }
    let Ok(params) = Params::new(SCRYPT_LOG_N, SCRYPT_R, SCRYPT_P, expected.len()) else {
        return false;
    };
    let mut derived = vec![0u8; expected.len()];
    if scrypt(password.as_bytes(), &salt, &params, &mut derived).is_err() {
        return false;
    }
    derived.ct_eq(&expected).into()
}

/// Generate a cryptographically random hex nonce.
pub fn generate_nonce(num_bytes: usize) -> String {
    let mut buf = vec![0u8; num_bytes];
    rand::thread_rng().fill(buf.as_mut_slice());
    hex::encode(buf)
}

/// Generate a human-readable default class secret key (e.g. `ABCD-2345-EFGH`).
pub fn generate_class_secret() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::thread_rng();
    let mut groups = Vec::with_capacity(3);
    for _ in 0..3 {
        let g: String = (0..4)
            .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
            .collect();
        groups.push(g);
    }
    groups.join("-")
}

/// Generate a high-entropy bearer token for the local MCP server.
pub fn generate_mcp_token() -> String {
    use base64::Engine;
    let mut bytes = [0u8; 24];
    rand::thread_rng().fill(&mut bytes);
    format!("cm_{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes))
}

/// Derive a non-reversible 16-hex-char tag for UDP LAN discovery so the PSK is never broadcast.
pub fn compute_discovery_tag(classroom_id: &str, class_secret: &str) -> String {
    let input = format!("discover:{}:{class_secret}", classroom_id.trim().to_lowercase());
    let digest = Sha256::digest(input.as_bytes());
    hex::encode(digest)[..16].to_string()
}

/// Compute HMAC-SHA256 challenge response for mutual session authentication.
pub fn compute_session_hmac(class_secret: &str, classroom_id: &str, nonce: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(class_secret.as_bytes())
        .expect("HMAC accepts keys of any size");
    let msg = format!("{}:{nonce}", classroom_id.trim().to_lowercase());
    mac.update(msg.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// Verify a client's challenge-response HMAC in constant time.
pub fn verify_session_hmac(
    class_secret: &str,
    classroom_id: &str,
    nonce: &str,
    candidate_hmac: &str,
) -> bool {
    if candidate_hmac.is_empty() {
        return false;
    }
    let expected = compute_session_hmac(class_secret, classroom_id, nonce);
    expected.as_bytes().ct_eq(candidate_hmac.as_bytes()).into()
}

/// Format raw bytes as uppercase colon-separated hex (e.g. `AA:BB:CC:...`).
pub fn format_fingerprint(digest: &[u8]) -> String {
    digest
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Compute SHA-256 fingerprint string of a DER-encoded X.509 certificate.
pub fn fingerprint_der(der: &[u8]) -> String {
    let hash = Sha256::digest(der);
    format_fingerprint(&hash)
}

/// Ensure the `rustls` ring crypto provider is installed (idempotent).
pub fn ensure_crypto_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// Ensure a self-signed TLS certificate & private key exist at `cert_path`/`key_path`.
/// Returns the uppercase colon-separated SHA-256 certificate fingerprint.
pub fn ensure_tls_certificate(
    cert_path: &Path,
    key_path: &Path,
    common_name: Option<&str>,
) -> Result<String> {
    if cert_path.exists() && key_path.exists() {
        if let Ok(fp) = read_pem_cert_fingerprint(cert_path) {
            return Ok(fp);
        }
    }

    if let Some(parent) = cert_path.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Some(parent) = key_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let cn = common_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| {
            std::env::var("COMPUTERNAME").unwrap_or_else(|_| "ClassroomTeacher".to_string())
        });

    let mut params = CertificateParams::default();
    let mut dn = DistinguishedName::new();
    dn.push(DnType::OrganizationName, "ClassroomManager LAN");
    dn.push(DnType::CommonName, &cn);
    params.distinguished_name = dn;
    params.subject_alt_names = vec![
        SanType::DnsName("localhost".try_into()?),
        SanType::IpAddress(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1))),
    ];
    if let Ok(dns_cn) = cn.clone().try_into() {
        params.subject_alt_names.push(SanType::DnsName(dns_cn));
    }
    // Valid for 5 years
    let now = time::OffsetDateTime::now_utc();
    params.not_before = now - time::Duration::minutes(5);
    params.not_after = now + time::Duration::days(1825);

    let key_pair = KeyPair::generate()?;
    let cert = params.self_signed(&key_pair)?;
    let cert_pem = cert.pem();
    let key_pem = key_pair.serialize_pem();
    let fp = fingerprint_der(cert.der().as_ref());

    fs::write(cert_path, cert_pem.as_bytes())?;
    fs::write(key_path, key_pem.as_bytes())?;
    Ok(fp)
}

fn read_pem_cert_fingerprint(cert_path: &Path) -> Result<String> {
    let data = fs::read(cert_path)?;
    let mut reader = BufReader::new(data.as_slice());
    let cert = rustls_pemfile::certs(&mut reader)
        .next()
        .ok_or_else(|| anyhow!("No certificate found in {}", cert_path.display()))??;
    Ok(fingerprint_der(cert.as_ref()))
}

/// Build a hardened TLS 1.2/1.3 `rustls::ServerConfig` from PEM files.
pub fn create_server_tls_config(cert_path: &Path, key_path: &Path) -> Result<Arc<ServerConfig>> {
    ensure_crypto_provider();
    let cert_bytes = fs::read(cert_path).with_context(|| format!("Reading {}", cert_path.display()))?;
    let key_bytes = fs::read(key_path).with_context(|| format!("Reading {}", key_path.display()))?;

    let certs: Vec<CertificateDer<'static>> =
        rustls_pemfile::certs(&mut BufReader::new(cert_bytes.as_slice()))
            .collect::<std::result::Result<Vec<_>, _>>()?;
    if certs.is_empty() {
        return Err(anyhow!("Certificate chain is empty"));
    }
    let key: PrivateKeyDer<'static> =
        rustls_pemfile::private_key(&mut BufReader::new(key_bytes.as_slice()))?
            .ok_or_else(|| anyhow!("Private key not found"))?;

    let cfg = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certs, key)?;
    Ok(Arc::new(cfg))
}

/// Custom LAN certificate verifier allowing self-signed teacher certs while enforcing
/// optional SHA-256 fingerprint pinning and capturing the peer's fingerprint for dedup.
#[derive(Debug)]
struct LanCertVerifier {
    pinned: Option<String>,
    observed_fp: Arc<Mutex<String>>,
}

impl ServerCertVerifier for LanCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        let fp = fingerprint_der(end_entity.as_ref());
        if let Ok(mut guard) = self.observed_fp.lock() {
            *guard = fp.clone();
        }
        if let Some(expected) = &self.pinned {
            if !expected.is_empty() && fp.to_uppercase() != expected.to_uppercase() {
                return Err(rustls::Error::General(format!(
                    "TLS fingerprint mismatch: expected {expected}, got {fp}"
                )));
            }
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &rustls::crypto::ring::default_provider().signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &rustls::crypto::ring::default_provider().signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::ring::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Build a TLS 1.2/1.3 `ClientConfig` for LAN self-signed certs with optional SHA-256 pinning.
/// Returns `(client_config, observed_fingerprint_handle)`.
pub fn create_client_tls_config(
    pinned_fingerprint: Option<&str>,
) -> (Arc<ClientConfig>, Arc<Mutex<String>>) {
    ensure_crypto_provider();
    let observed = Arc::new(Mutex::new(String::new()));
    let pinned = pinned_fingerprint
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty());
    let verifier = Arc::new(LanCertVerifier {
        pinned,
        observed_fp: observed.clone(),
    });
    let cfg = ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    (Arc::new(cfg), observed)
}

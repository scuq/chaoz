//! The certificate of the server (ADR-027). The server makes a self-signed certificate at the
//! first start, so that the traffic from the reverse proxy is encrypted and HTTP/3 works. The
//! proxy trusts this one certificate. A certificate from files replaces it.

use crate::config::Config;
use crate::keys::{self, MasterKey};
use crate::{Error, Result};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The lifetime of the self-signed certificate: 10 years.
pub const SELF_SIGNED_DAYS: i64 = 3650;
const TLS_DIR: &str = "tls";
const CERT_FILE: &str = "cert.pem";
const KEY_FILE: &str = "key.sealed";

/// The certificate and its key.
pub struct Identity {
    pub certs: Vec<CertificateDer<'static>>,
    pub key: PrivateKeyDer<'static>,
    /// The certificate in PEM form, for the proxy.
    pub cert_pem: String,
    /// Where the proxy finds the certificate.
    pub cert_path: PathBuf,
    /// True if the server made the certificate itself.
    pub self_signed: bool,
}

impl Identity {
    /// The SHA-256 fingerprint of the certificate, as pairs of hexadecimal characters.
    pub fn fingerprint(&self) -> String {
        let hash = Sha256::digest(self.certs[0].as_ref());
        hash.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
    }
}

/// The path of the self-signed certificate in the data directory.
pub fn cert_path(data_dir: &Path) -> PathBuf {
    data_dir.join(TLS_DIR).join(CERT_FILE)
}

/// Loads the certificate: from the files of the configuration, else the self-signed one, which
/// the server makes if there is none.
pub fn load_or_create(config: &Config, master: &MasterKey) -> Result<Identity> {
    if let (Some(cert), Some(key)) = (&config.cert_file, &config.key_file) {
        return from_files(cert, key);
    }
    if !cert_path(&config.data_dir).exists() {
        create(config, master)?;
    }
    load_self_signed(&config.data_dir, master)
}

/// Makes a new self-signed certificate and key, in place of the old one. The key file is sealed
/// with the master key. The certificate file is public.
pub fn create(config: &Config, master: &MasterKey) -> Result<()> {
    let err = |e: rcgen::Error| Error::Tls(format!("cannot make the certificate: {e}"));
    let key = rcgen::KeyPair::generate().map_err(err)?;
    let mut params = rcgen::CertificateParams::new(config.cert_names.clone()).map_err(err)?;
    let now = time::OffsetDateTime::now_utc();
    // One day back, for a proxy with a clock that is behind.
    params.not_before = now - time::Duration::days(1);
    params.not_after = now + time::Duration::days(SELF_SIGNED_DAYS);
    params.distinguished_name = rcgen::DistinguishedName::new();
    params.distinguished_name.push(rcgen::DnType::CommonName, config.cert_names[0].clone());
    let cert = params.self_signed(&key).map_err(err)?;
    let dir = config.data_dir.join(TLS_DIR);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(KEY_FILE), keys::seal(&master.derive("tls"), &key.serialize_der())?)?;
    std::fs::write(dir.join(CERT_FILE), cert.pem())?;
    Ok(())
}

fn load_self_signed(data_dir: &Path, master: &MasterKey) -> Result<Identity> {
    let dir = data_dir.join(TLS_DIR);
    let cert_pem = std::fs::read_to_string(dir.join(CERT_FILE))?;
    let key = keys::open(&master.derive("tls"), &std::fs::read(dir.join(KEY_FILE))?)
        .map_err(|_| Error::Tls("cannot open the key of the certificate: wrong master key".into()))?;
    Ok(Identity {
        certs: parse_certs(&cert_pem)?,
        key: PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
        cert_pem,
        cert_path: dir.join(CERT_FILE),
        self_signed: true,
    })
}

/// Seals the key of the self-signed certificate with a new master key, if there is one.
pub fn reseal(data_dir: &Path, old: &MasterKey, new: &MasterKey) -> Result<()> {
    let path = data_dir.join(TLS_DIR).join(KEY_FILE);
    if !path.exists() {
        return Ok(());
    }
    let key = keys::open(&old.derive("tls"), &std::fs::read(&path)?)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, keys::seal(&new.derive("tls"), &key)?)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

fn from_files(cert: &Path, key: &Path) -> Result<Identity> {
    let cert_pem = std::fs::read_to_string(cert).map_err(|e| Error::Tls(format!("cannot read {}: {e}", cert.display())))?;
    let key_pem = std::fs::read(key).map_err(|e| Error::Tls(format!("cannot read {}: {e}", key.display())))?;
    let key = rustls_pemfile::private_key(&mut key_pem.as_slice())
        .map_err(|e| Error::Tls(format!("{}: {e}", key.display())))?
        .ok_or_else(|| Error::Tls(format!("{} has no private key", key.display())))?;
    Ok(Identity { certs: parse_certs(&cert_pem)?, key, cert_pem, cert_path: cert.to_path_buf(), self_signed: false })
}

fn parse_certs(pem: &str) -> Result<Vec<CertificateDer<'static>>> {
    let certs: Vec<_> = rustls_pemfile::certs(&mut pem.as_bytes())
        .collect::<std::result::Result<_, _>>()
        .map_err(|e| Error::Tls(format!("the certificate file is not PEM: {e}")))?;
    if certs.is_empty() {
        return Err(Error::Tls("the certificate file has no certificate".into()));
    }
    Ok(certs)
}

/// The TLS settings of a listener: TLS 1.3 and, for TCP, TLS 1.2, with the protocols of `alpn`.
pub fn server_config(identity: &Identity, alpn: &[&[u8]], tls13_only: bool) -> Result<rustls::ServerConfig> {
    let versions: &[&rustls::SupportedProtocolVersion] =
        if tls13_only { &[&rustls::version::TLS13] } else { &[&rustls::version::TLS13, &rustls::version::TLS12] };
    // The ring provider builds with no C tool chain of its own, for the static binary. It has no
    // post-quantum key exchange; the reverse proxy does the TLS of the public address.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let mut config = rustls::ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(versions)
        .map_err(|e| Error::Tls(e.to_string()))?
        .with_no_client_auth()
        .with_single_cert(identity.certs.clone(), identity.key.clone_key())
        .map_err(|e| Error::Tls(format!("the certificate and the key do not fit: {e}")))?;
    config.alpn_protocols = alpn.iter().map(|p| p.to_vec()).collect();
    Ok(config)
}

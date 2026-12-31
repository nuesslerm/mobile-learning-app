//! The certificate authority of an explicit proxy. A leaf is made per approved host, and the real server's certificate is
//! validated against the public roots and any extra fixture CA. The default authority lives for one process.
use super::http1::{write_answer, Head};
use mimic_core::json::sha256_label;
use mimic_proxy_core::domain::host_policy::Seen;
use rcgen::{BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair, KeyUsagePurpose};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, ServerConfig, ServerConnection, StreamOwned};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, DirBuilder, File};
use std::io::{self, Write};
use serde_json::{json, Value};
use std::net::{SocketAddr, TcpStream};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub type ServerSide = StreamOwned<ServerConnection, TcpStream>;
pub type ClientSide = StreamOwned<ClientConnection, TcpStream>;

const ENROLLMENT_PATH: &str = "/mimic/ca.cer";
const HTTP1: &[u8] = b"http/1.1";

fn said(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub struct Authority {
    issuer: Issuer<'static, KeyPair>,
    pem: String,
    der: CertificateDer<'static>,
    leaves: Mutex<HashMap<String, Arc<ServerConfig>>>,
    persistent_name: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct StoredCa {
    certificate: String,
    private_key: String,
}

impl Authority {
    pub fn new() -> Result<Authority, String> {
        Self::generate(None)
    }

    fn generate(name: Option<&str>) -> Result<Self, String> {
        let key = KeyPair::generate().map_err(said)?;
        let mut ca = CertificateParams::new(Vec::<String>::new()).map_err(said)?;
        let label = name.map(|n| format!("wf mimic proxy test CA ({n})"))
            .unwrap_or_else(|| "wf mimic proxy test CA (disposable)".into());
        ca.distinguished_name.push(DnType::CommonName, label);
        ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        ca.key_usages = vec![KeyUsagePurpose::KeyCertSign];
        let certificate = ca.self_signed(&key).map_err(said)?;
        Ok(Self {
            issuer: Issuer::new(ca, key), pem: certificate.pem(), der: certificate.der().clone(),
            leaves: Mutex::default(), persistent_name: name.map(str::to_string),
        })
    }

    pub fn export(name: Option<&str>, destination: &Path) -> Result<Self, String> {
        let authority = match name {
            Some(name) => {
                let path = ca_path(name)?;
                let authority = Self::load_or_create(name, &path)?;
                if let Ok(target) = fs::metadata(destination) {
                    let source = fs::metadata(&path).map_err(said)?;
                    if (target.dev(), target.ino()) == (source.dev(), source.ino()) {
                        return Err("--ca-out must be separate from the private CA file".into());
                    }
                }
                authority
            }
            None => Self::new()?,
        };
        fs::write(destination, &authority.pem).map_err(|e| format!("{}: {e}", destination.display()))?;
        Ok(authority)
    }

    fn load_or_create(name: &str, path: &Path) -> Result<Self, String> {
        match fs::symlink_metadata(path) {
            Ok(_) => return Self::load(name, path),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(said(error)),
        }
        let ca = Self::generate(Some(name))?;
        let stored = StoredCa { certificate: ca.pem.clone(), private_key: ca.issuer.key().serialize_pem() };
        let dir = path.parent().expect("CA file has a state directory");
        let mut pending = tempfile::NamedTempFile::new_in(dir).map_err(said)?;
        serde_json::to_writer(&mut pending, &stored).map_err(said)?;
        pending.flush().and_then(|_| pending.as_file().sync_all()).map_err(said)?;
        match pending.persist_noclobber(path) {
            Ok(_) => {
                File::open(dir).and_then(|dir| dir.sync_all()).map_err(said)?;
                Ok(ca)
            }
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => Self::load(name, path),
            Err(error) => Err(said(error.error)),
        }
    }

    fn load(name: &str, path: &Path) -> Result<Self, String> {
        let metadata = fs::symlink_metadata(path).map_err(said)?;
        if !metadata.is_file() || metadata.permissions().mode() & 0o077 != 0 {
            return Err("The CA key must be a private regular file (mode 0600)".into());
        }
        let stored: StoredCa = serde_json::from_reader(File::open(path).map_err(said)?)
            .map_err(|_| "The stored CA could not be decoded")?;
        let der = CertificateDer::from_pem_slice(stored.certificate.as_bytes()).map_err(said)?;
        let private = PrivateKeyDer::from_pem_slice(stored.private_key.as_bytes()).map_err(said)?;
        let provider = rustls::crypto::ring::default_provider();
        rustls::sign::CertifiedKey::from_der(vec![der.clone()], private, &provider).map_err(said)?;
        let key = KeyPair::from_pem(&stored.private_key).map_err(said)?;
        let issuer = Issuer::from_ca_cert_der(&der, key).map_err(said)?;
        Ok(Self {
            issuer, pem: stored.certificate, der, leaves: Mutex::default(),
            persistent_name: Some(name.into()),
        })
    }

    pub fn certificate_der(&self) -> &[u8] {
        self.der.as_ref()
    }

    pub fn enrollment(&self, listen: SocketAddr) -> Value {
        let mut details = json!({
            "url": format!("http://{listen}{ENROLLMENT_PATH}"),
            "fingerprint": sha256_label(self.certificate_der()),
            "install": "Download the CA certificate on the disposable client and install it. On iOS use Settings > General > VPN & Device Management.",
            "trust": "Trust the downloaded CA for server authentication. On iOS enable full trust under Settings > General > About > Certificate Trust Settings.",
            "remove": "Remove the CA from the client trust store at the end. On iOS remove its profile under Settings > General > VPN & Device Management.",
        });
        if let Some(name) = &self.persistent_name {
            details["name"] = json!(name);
            details["remove"] = json!("Restore the phone's Wi-Fi proxy after each run. Remove this CA profile when retiring it.");
        }
        details
    }

    pub fn serve_enrollment(&self, client: &mut TcpStream, head: &Head, method: &str, target: &str) -> io::Result<bool> {
        if method != "GET" || target != ENROLLMENT_PATH {
            return Ok(false);
        }
        let listen = client.local_addr()?;
        let local_host = head.get("host").is_some_and(|host| {
            host.parse::<SocketAddr>() == Ok(listen) || (listen.ip().is_loopback() && host.eq_ignore_ascii_case(&format!("localhost:{}", listen.port())))
        });
        if !local_host {
            return Ok(false);
        }
        let headers = [
            ("Content-Type".into(), "application/x-x509-ca-cert".into()),
            ("Content-Disposition".into(), "attachment; filename=mimic-ca.cer".into()),
            ("Cache-Control".into(), "no-store".into()),
        ];
        write_answer(client, 200, &headers, self.certificate_der(), method)?;
        Ok(true)
    }

    fn leaf(&self, host: &str) -> Result<Arc<ServerConfig>, String> {
        let key = KeyPair::generate().map_err(said)?;
        let mut leaf = CertificateParams::new(vec![host.to_string()]).map_err(said)?;
        leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        let certificate = leaf.signed_by(&key, &self.issuer).map_err(said)?;
        let chain = vec![CertificateDer::from_pem_slice(certificate.pem().as_bytes()).map_err(said)?];
        let key = PrivateKeyDer::from_pem_slice(key.serialize_pem().as_bytes()).map_err(said)?;
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let mut config = ServerConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(said)?.with_no_client_auth().with_single_cert(chain, key).map_err(said)?;
        config.alpn_protocols = vec![HTTP1.to_vec()];
        Ok(Arc::new(config))
    }

    /// The client's side of an intercepted connection, as the approved host.
    pub fn accept(&self, host: &str, client: TcpStream) -> Result<ServerSide, String> {
        let config = {
            let mut leaves = self.leaves.lock().unwrap_or_else(|e| e.into_inner());
            match leaves.get(host) {
                Some(have) => have.clone(),
                None => {
                    let made = self.leaf(host)?;
                    leaves.insert(host.to_string(), made.clone());
                    made
                }
            }
        };
        Ok(StreamOwned::new(ServerConnection::new(config).map_err(said)?, client))
    }
}

fn ca_path(name: &str) -> Result<PathBuf, String> {
    if name.is_empty() || name.len() > 32 || !name.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')) {
        return Err("Use a CA name of 1–32 letters, digits, hyphens or underscores".into());
    }
    let state = std::env::var_os("XDG_STATE_HOME").filter(|p| !p.is_empty()).map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
        .filter(|p| p.is_absolute())
        .ok_or("Set XDG_STATE_HOME to an absolute private state path")?;
    let dir = state.join("wf/mimic-cas");
    DirBuilder::new().recursive(true).mode(0o700).create(&dir).map_err(said)?;
    let metadata = fs::symlink_metadata(&dir).map_err(said)?;
    if !metadata.is_dir() || metadata.permissions().mode() & 0o077 != 0 {
        return Err("The Mimic CA directory must be private (mode 0700)".into());
    }
    Ok(dir.join(format!("{name}.json")))
}

pub fn client_handshake_gap(host: String, error: &io::Error) -> Seen {
    let tls = error.get_ref().and_then(|cause| cause.downcast_ref::<rustls::Error>());
    if matches!(tls, Some(rustls::Error::NoApplicationProtocol)) {
        Seen::UnsupportedAlpn(host)
    } else {
        Seen::RejectedCa(host)
    }
}

/// How the proxy reaches a real server: the public roots, plus the CA of a fixture server when one is named.
pub fn upstream_config(extra_ca: Option<&Path>) -> Result<Arc<ClientConfig>, String> {
    let mut roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    if let Some(path) = extra_ca {
        let pem = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        for certificate in CertificateDer::pem_slice_iter(&pem) {
            roots.add(certificate.map_err(|e| format!("{}: {e}", path.display()))?).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(said)?.with_root_certificates(roots).with_no_client_auth();
    config.alpn_protocols = vec![HTTP1.to_vec()];
    Ok(Arc::new(config))
}

/// The server's side of an intercepted connection. The certificate is checked when the first bytes cross.
pub fn connect(config: &Arc<ClientConfig>, host: &str, server: TcpStream) -> Result<ClientSide, String> {
    let name = ServerName::try_from(host.to_string()).map_err(said)?;
    Ok(StreamOwned::new(ClientConnection::new(config.clone(), name).map_err(said)?, server))
}

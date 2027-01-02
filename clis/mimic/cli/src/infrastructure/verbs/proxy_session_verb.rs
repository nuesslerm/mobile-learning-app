use super::{fail, Done, Fail};
use crate::infrastructure::adapters::{device_network::IosNetwork, session_journal::FileJournal, tls::Authority};
use mimic_core::json::sha256_label;
use mimic_proxy_core::application::device_session::{BeginDeviceSession, BeginDeviceSessionHandler, RestoreDeviceSession, RestoreDeviceSessionHandler};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::path::PathBuf;
use use_case::blocking::UseCase;
use wf_kit::args::Parsed;

const RESTORE: &str = "wf mimic proxy restore --device <simulator-udid> --proxy-service <name> --allow-host-proxy";

pub(super) fn mac_service_name(service: &str) -> &str {
    if service.eq_ignore_ascii_case("wifi") {
        "Wi-Fi"
    } else {
        service
    }
}

pub(super) struct DeviceSession {
    network: IosNetwork,
    journal: FileJournal,
    active: bool,
}

impl DeviceSession {
    fn open(p: &Parsed) -> Result<Self, Fail> {
        let service = p.val("proxy-service").filter(|s| !s.trim().is_empty()).map(mac_service_name)
            .ok_or_else(|| fail("Name the Mac network service with --proxy-service", RESTORE))?;
        let device = p.val("device")
            .filter(|s| s.len() == 36 && s.split('-').map(str::len).eq([8, 4, 4, 4, 12]) && s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-'))
            .ok_or_else(|| fail("--device requires an iOS simulator UDID", RESTORE))?.to_ascii_uppercase();
        if !p.flag("allow-host-proxy") && !ci_host::job::active() {
            return Err(fail("Changing the Mac proxy requires --allow-host-proxy", RESTORE));
        }
        let state = std::env::var_os("XDG_STATE_HOME").filter(|p| !p.is_empty()).map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")))
            .ok_or_else(|| fail("Set XDG_STATE_HOME to locate the proxy journal", RESTORE))?;
        let service_key = sha256_label(service.to_ascii_lowercase().as_bytes());
        let dir = state.join("wf/mimic-proxy").join(&service_key["sha256:".len()..]);
        let journal = FileJournal::open(&dir, json!([device, service]).to_string()).map_err(|e| fail(e, RESTORE))?;
        let canonical_dir = dir.canonicalize().map_err(|error| fail(error.to_string(), RESTORE))?;
        let session = sha256_label(json!([canonical_dir, &device]).to_string().as_bytes());
        let network = IosNetwork { device, service: service.into(), session: session["sha256:".len()..].to_string() };
        Ok(Self { network, journal, active: false })
    }

    pub(super) fn validate(p: &Parsed) -> Result<(), Fail> {
        let device = p.val("device").is_some();
        let service = p.val("proxy-service").is_some();
        if device != service || (p.flag("allow-host-proxy") && !device) {
            return Err(fail("Name both the simulator and its Mac network service", "use --device <UDID> and --proxy-service <name> with --allow-host"));
        }
        if device && p.val("allow-host").is_none() {
            return Err(fail("Device proxy sessions require explicit mode with --allow-host", "use --device and --proxy-service with --allow-host"));
        }
        Ok(())
    }

    pub(super) fn start(p: &Parsed, bound: SocketAddr, authority: &Authority) -> Result<Option<Self>, Fail> {
        if p.val("device").is_none() && p.val("proxy-service").is_none() {
            return Ok(None);
        }
        let mut session = Self::open(p)?;
        let cert = authority.certificate_der();
        UseCase::bind(BeginDeviceSessionHandler::new(&mut session.network, &mut session.journal))
            .run(BeginDeviceSession { proxy: bound, certificate: cert, fingerprint: &sha256_label(cert) })
            .map_err(|e| fail(e, RESTORE))?;
        session.active = true;
        Ok(Some(session))
    }

    pub(super) fn evidence(&self) -> Value {
        json!({"device": self.network.device, "proxy_service": self.network.service})
    }

    pub(super) fn finish(&mut self) -> Result<bool, Fail> {
        let active = std::mem::replace(&mut self.active, false);
        let restored = UseCase::bind(RestoreDeviceSessionHandler::new(&mut self.network, &mut self.journal)).run(RestoreDeviceSession).map_err(|e| fail(e, RESTORE))?;
        if active && !restored {
            return Err(fail("The active device session lost its restore journal", RESTORE));
        }
        Ok(restored)
    }
}

impl Drop for DeviceSession {
    fn drop(&mut self) {
        if self.active {
            if let Err(error) = self.finish() {
                eprintln!("mimic proxy device restore failed: {}. Run {}", error.error, error.next);
            }
        }
    }
}

pub(super) fn restore(p: &Parsed) -> Done {
    let mut session = DeviceSession::open(p)?;
    let restored = session.finish()?;
    Ok((json!({"ok": true, "restored": restored, "device_session": session.evidence()}), 0))
}

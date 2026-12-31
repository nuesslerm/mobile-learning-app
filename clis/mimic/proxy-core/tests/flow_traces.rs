//! What the proxy core leaves in the trace. A binary of its own, as `use_case::testing` asks.
use mimic_core::allowlist::Allowlist;
use mimic_core::cassette::{Kind, ToolInfo};
use mimic_core::differ::DiffOptions;
use mimic_proxy_core::application::check::{CheckCandidate, CheckCandidateHandler};
use mimic_proxy_core::application::device_session::{BeginDeviceSession, BeginDeviceSessionHandler, RestoreDeviceSession, RestoreDeviceSessionHandler};
use mimic_proxy_core::application::ports::{DeviceNetwork, RestorePoint, SessionJournal};
use mimic_proxy_core::domain::matching::Tolerance;
use mimic_proxy_core::domain::record::{default_rules, record, Meta};
use mimic_proxy_core::domain::replay::Replayer;
use mimic_proxy_core::domain::sanitize::Policy;
use mimic_proxy_core::testing::ReplayCandidate;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use use_case::blocking::UseCase;
use use_case::testing::Traced;

/// A device that takes every setting.
struct Device;

impl DeviceNetwork for Device {
    type Proxy = ();

    fn get_proxy(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn set_proxy(&mut self, _: SocketAddr) -> Result<(), String> {
        Ok(())
    }
    fn restore_proxy(&mut self, (): &()) -> Result<(), String> {
        Ok(())
    }
    fn is_trusted(&mut self, _: &str) -> Result<bool, String> {
        Ok(false)
    }
    fn add_trust(&mut self, _: &[u8]) -> Result<(), String> {
        Ok(())
    }
    fn remove_trust(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Default)]
struct Journal(Option<RestorePoint<()>>);

impl SessionJournal<()> for Journal {
    fn load(&mut self) -> Result<Option<RestorePoint<()>>, String> {
        Ok(self.0.clone())
    }
    fn save(&mut self, point: &RestorePoint<()>) -> Result<(), String> {
        self.0 = Some(point.clone());
        Ok(())
    }
    fn clear(&mut self) -> Result<(), String> {
        self.0 = None;
        Ok(())
    }
}

#[test]
fn given_a_traced_proxy_core_when_a_device_session_and_a_check_are_run_then_each_use_case_is_a_span_with_its_outcome() {
    // Given a device without a session, a candidate that replays an empty set, and what is traced
    let traced = Traced::default();
    let _watching = traced.watch();
    let (mut device, mut journal) = (Device, Journal::default());
    let meta = Meta { kind: Kind::Authored, target: None, tool: ToolInfo { mimic: "0".into(), git: None }, recorded_at: None, recorded_on: None, source: None, note: None };
    let set = record(&[], default_rules(), &Policy::default(), meta).unwrap().set;
    let mut candidate = ReplayCandidate::new(Replayer::new(&set, &[], Tolerance::default(), 0).unwrap());

    // When a session is begun twice and restored, and the candidate is checked
    let mut begin = UseCase::bind(BeginDeviceSessionHandler::new(&mut device, &mut journal));
    let ask = || BeginDeviceSession { proxy: "127.0.0.1:8080".parse().unwrap(), certificate: b"public", fingerprint: "f" };
    assert_eq!((begin.run(ask()).is_ok(), begin.run(ask()).is_ok()), (true, false));
    assert_eq!(UseCase::bind(RestoreDeviceSessionHandler::new(&mut device, &mut journal)).run(RestoreDeviceSession), Ok(true));
    UseCase::bind(CheckCandidateHandler::new(&mut candidate))
        .run(CheckCandidate { set: &set, secret_keys: &[], opts: &DiffOptions::default(), allow: &Allowlist::default(), known: vec![], settle_ms: 0 })
        .unwrap();

    // Then each is in the trace under its own name, and only the second begin is an error
    let ok = || vec!["ok".to_string()];
    assert_eq!(traced.answered(), BTreeMap::from([("BeginDeviceSession".to_string(), vec!["ok".to_string(), "error".to_string()]), ("CheckCandidate".to_string(), ok()), ("RestoreDeviceSession".to_string(), ok())]));
}

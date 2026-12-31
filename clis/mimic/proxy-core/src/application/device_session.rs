use super::ports::{DeviceNetwork, RestorePoint, SessionJournal};
use core::net::SocketAddr;
use use_case::blocking::{Handler, Message};

/// Sends a device's traffic to the proxy and makes the device trust its certificate; what was there before is in the journal first.
pub struct BeginDeviceSession<'a> {
    pub proxy: SocketAddr,
    pub certificate: &'a [u8],
    pub fingerprint: &'a str,
}

impl Message for BeginDeviceSession<'_> {
    type Output = ();
    type Error = String;
}

/// Gives a device back what the journal holds and answers whether there was anything to give back.
pub struct RestoreDeviceSession;

impl Message for RestoreDeviceSession {
    type Output = bool;
    type Error = String;
}

pub struct BeginDeviceSessionHandler<'a, Network, Journal> {
    network: &'a mut Network,
    journal: &'a mut Journal,
}

impl<'a, Network, Journal> BeginDeviceSessionHandler<'a, Network, Journal> {
    pub fn new(network: &'a mut Network, journal: &'a mut Journal) -> Self {
        Self { network, journal }
    }
}

impl<Network: DeviceNetwork, Journal: SessionJournal<Network::Proxy>> Handler<BeginDeviceSession<'_>> for BeginDeviceSessionHandler<'_, Network, Journal> {
    fn handle(&mut self, BeginDeviceSession { proxy, certificate, fingerprint }: BeginDeviceSession<'_>) -> Result<(), String> {
        let (network, journal) = (&mut *self.network, &mut *self.journal);
        if journal.load()?.is_some() {
            return Err("An unfinished proxy session must be restored before starting another".into());
        }

        let point = RestorePoint {
            proxy: network.get_proxy()?,
            certificate: fingerprint.into(),
            was_trusted: network.is_trusted(fingerprint)?,
        };
        journal.save(&point)?;

        let applied = (|| {
            if !point.was_trusted {
                network.add_trust(certificate)?;
            }
            network.set_proxy(proxy)
        })();
        if let Err(error) = applied {
            return match restored(network, journal) {
                Ok(_) => Err(error),
                Err(restore_error) => Err(format!("{error}. Restore failed: {restore_error}")),
            };
        }
        Ok(())
    }
}

pub struct RestoreDeviceSessionHandler<'a, Network, Journal> {
    network: &'a mut Network,
    journal: &'a mut Journal,
}

impl<'a, Network, Journal> RestoreDeviceSessionHandler<'a, Network, Journal> {
    pub fn new(network: &'a mut Network, journal: &'a mut Journal) -> Self {
        Self { network, journal }
    }
}

impl<Network: DeviceNetwork, Journal: SessionJournal<Network::Proxy>> Handler<RestoreDeviceSession> for RestoreDeviceSessionHandler<'_, Network, Journal> {
    fn handle(&mut self, _: RestoreDeviceSession) -> Result<bool, String> {
        restored(self.network, self.journal)
    }
}

fn restored<Network: DeviceNetwork>(
    network: &mut Network,
    journal: &mut impl SessionJournal<Network::Proxy>,
) -> Result<bool, String> {
    let Some(point) = journal.load()? else {
        return Ok(false);
    };

    let proxy = network.restore_proxy(&point.proxy);
    let trust = if point.was_trusted {
        Ok(())
    } else {
        network.remove_trust(&point.certificate)
    };
    match (proxy, trust) {
        (Ok(()), Ok(())) => journal.clear()?,
        (Err(error), Ok(())) | (Ok(()), Err(error)) => return Err(error),
        (Err(proxy), Err(trust)) => return Err(format!("Proxy: {proxy}. Trust: {trust}")),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use use_case::blocking::UseCase;

    #[derive(Default)]
    struct Device {
        proxy: Option<SocketAddr>,
        trusted: BTreeSet<String>,
        fail_restore: bool,
    }

    impl DeviceNetwork for Device {
        type Proxy = Option<SocketAddr>;

        fn get_proxy(&mut self) -> Result<Self::Proxy, String> {
            Ok(self.proxy)
        }

        fn set_proxy(&mut self, address: SocketAddr) -> Result<(), String> {
            self.proxy = Some(address);
            Ok(())
        }

        fn restore_proxy(&mut self, proxy: &Self::Proxy) -> Result<(), String> {
            if self.fail_restore {
                return Err("could not restore the proxy".into());
            }
            self.proxy = *proxy;
            Ok(())
        }

        fn is_trusted(&mut self, fingerprint: &str) -> Result<bool, String> {
            Ok(self.trusted.contains(fingerprint))
        }

        fn add_trust(&mut self, certificate: &[u8]) -> Result<(), String> {
            self.trusted.insert(mimic_core::json::sha256_label(certificate));
            Ok(())
        }

        fn remove_trust(&mut self, fingerprint: &str) -> Result<(), String> {
            self.trusted.remove(fingerprint);
            Ok(())
        }
    }

    #[derive(Default)]
    struct Journal(Option<RestorePoint<Option<SocketAddr>>>);

    impl SessionJournal<Option<SocketAddr>> for Journal {
        fn load(&mut self) -> Result<Option<RestorePoint<Option<SocketAddr>>>, String> {
            Ok(self.0.clone())
        }

        fn save(&mut self, point: &RestorePoint<Option<SocketAddr>>) -> Result<(), String> {
            self.0 = Some(point.clone());
            Ok(())
        }

        fn clear(&mut self) -> Result<(), String> {
            self.0 = None;
            Ok(())
        }
    }

    fn begin(device: &mut Device, journal: &mut Journal, proxy: SocketAddr, certificate: &[u8], fingerprint: &str) -> Result<(), String> {
        UseCase::bind(BeginDeviceSessionHandler::new(device, journal)).run(BeginDeviceSession { proxy, certificate, fingerprint })
    }

    fn restore(device: &mut Device, journal: &mut Journal) -> Result<bool, String> {
        UseCase::bind(RestoreDeviceSessionHandler::new(device, journal)).run(RestoreDeviceSession)
    }

    #[test]
    fn given_a_device_with_existing_settings_when_restored_after_a_session_then_its_proxy_and_trust_are_unchanged() {
        let original = "127.0.0.1:3128".parse().unwrap();
        let capture = "127.0.0.1:8080".parse().unwrap();
        let mut device = Device { proxy: Some(original), trusted: BTreeSet::from(["original".into()]), fail_restore: false };
        let expected_trust = device.trusted.clone();
        let mut journal = Journal::default();
        let fingerprint = mimic_core::json::sha256_label(b"public certificate");

        begin(&mut device, &mut journal, capture, b"public certificate", &fingerprint).unwrap();
        assert_eq!(device.proxy, Some(capture));
        assert!(device.trusted.contains(&fingerprint));

        assert!(restore(&mut device, &mut journal).unwrap());
        assert_eq!(device.proxy, Some(original));
        assert_eq!(device.trusted, expected_trust);
        assert!(!restore(&mut device, &mut journal).unwrap());
    }

    #[test]
    fn given_a_proxy_restore_failure_when_restore_is_retried_then_the_point_is_kept_and_existing_trust_survives() {
        let capture = "127.0.0.1:8080".parse().unwrap();
        let fingerprint = mimic_core::json::sha256_label(b"public certificate");
        let mut device = Device { trusted: BTreeSet::from([fingerprint.clone()]), ..Device::default() };
        let expected_trust = device.trusted.clone();
        let mut journal = Journal::default();
        begin(&mut device, &mut journal, capture, b"public certificate", &fingerprint).unwrap();
        device.fail_restore = true;

        assert_eq!(restore(&mut device, &mut journal).unwrap_err(), "could not restore the proxy");
        assert!(journal.load().unwrap().is_some());
        assert_eq!(device.trusted, expected_trust);
        device.fail_restore = false;
        assert!(restore(&mut device, &mut journal).unwrap());
        assert_eq!(device.proxy, None);
        assert_eq!(device.trusted, expected_trust);
    }
}

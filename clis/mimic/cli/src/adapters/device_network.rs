use mimic_proxy_core::application::ports::DeviceNetwork;
use serde_json::Value;
use std::io::Write;
use std::net::SocketAddr;
use std::process::{Command, Stdio};

pub struct IosNetwork {
    pub device: String,
    pub service: String,
    pub session: String,
}

impl IosNetwork {
    fn call(&self, action: &[&str], input: Option<&[u8]>) -> Result<Value, String> {
        let executable = std::env::var_os("WF_IOS_HARNESS_BIN").unwrap_or_else(|| "wf".into());
        let mut cmd = Command::new(executable);
        cmd.env("WF_USAGE", "off").arg("ios").args(action).args(["--device", &self.device])
            .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped()).stderr(Stdio::inherit());
        if action[0] == "proxy" {
            cmd.args(["--service", &self.service, "--managed-session", &self.session, "--allow-host-proxy"]);
        }
        let mut child = cmd.spawn().map_err(|e| format!("Could not start wf ios {} {}: {e}", action[0], action[1]))?;
        let written = input.map_or(Ok(()), |bytes| child.stdin.take().expect("piped input").write_all(bytes));
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        let response: Value = serde_json::from_slice(&out.stdout)
            .map_err(|_| format!("wf ios {} {} did not return a JSON result ({})", action[0], action[1], out.status))?;
        if !out.status.success() || response["ok"] != true {
            return Err(response["error"].as_str().unwrap_or("The iOS network command failed").to_owned());
        }
        written.map_err(|e| e.to_string())?;
        Ok(response["result"].clone())
    }
}

impl DeviceNetwork for IosNetwork {
    type Proxy = Value;

    fn get_proxy(&mut self) -> Result<Self::Proxy, String> {
        self.call(&["proxy", "get"], None)
    }

    fn set_proxy(&mut self, address: SocketAddr) -> Result<(), String> {
        self.call(&["proxy", "set", "--address", &address.to_string()], None).map(|_| ())
    }

    fn restore_proxy(&mut self, snapshot: &Self::Proxy) -> Result<(), String> {
        let result = self.call(&["proxy", "restore"], None)?;
        if result["restored"] == true || result.get("proxy") == Some(snapshot) {
            return Ok(());
        }
        Err("No matching protected snapshot. Restore the earlier session's snapshot with wf ios proxy restore before retrying".into())
    }

    fn is_trusted(&mut self, fingerprint: &str) -> Result<bool, String> {
        self.call(&["trust", "get", "--fingerprint", fingerprint], None)?["trusted"].as_bool()
            .ok_or_else(|| "wf ios trust get did not return its trust state".into())
    }

    fn add_trust(&mut self, certificate: &[u8]) -> Result<(), String> {
        self.call(&["trust", "add", "--certificate", "-"], Some(certificate)).map(|_| ())
    }

    fn remove_trust(&mut self, fingerprint: &str) -> Result<(), String> {
        self.call(&["trust", "remove", "--fingerprint", fingerprint], None).map(|_| ())
    }
}

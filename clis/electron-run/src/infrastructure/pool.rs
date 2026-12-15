use std::fs;
use std::path::Path;
use std::process::Command;

pub const POOL: u32 = 3;
pub const FIRST_UID: u32 = 481;
pub const BASE_PORT: u16 = 9400;
const STATE_DIR: &str = "/var/db/mimic-run";
const SUDOERS: &str = "/etc/sudoers.d/mimic-run";

pub fn user(slot: u32) -> String {
    format!("mimic-run-{slot}")
}

pub fn listener_port(slot: u32) -> u16 {
    BASE_PORT + slot as u16
}

fn anchor(slot: u32) -> String {
    format!("com.apple/mimic-run-{slot}")
}

pub fn label(slot: u32) -> String {
    format!("com.mimic-run.{slot}")
}

fn plist_path(slot: u32) -> String {
    format!("{STATE_DIR}/{slot}.plist")
}

pub fn plist(slot: u32) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>{l}</string>\n<key>UserName</key><string>{u}</string>\n<key>ProgramArguments</key><array><string>/bin/sh</string><string>/Users/{u}/run.sh</string></array>\n<key>WorkingDirectory</key><string>/Users/{u}</string>\n<key>StandardOutPath</key><string>/Users/{u}/run.log</string>\n<key>StandardErrorPath</key><string>/Users/{u}/run.log</string>\n<key>RunAtLoad</key><true/>\n</dict></plist>\n",
        l = label(slot),
        u = user(slot)
    )
}

fn rules_path(slot: u32) -> String {
    format!("{STATE_DIR}/{slot}.rules")
}

pub fn rules(slot: u32) -> String {
    format!(
        "pass out quick route-to lo0 inet proto tcp from any to any user {} keep state\nrdr pass on lo0 inet proto tcp from any to any -> 127.0.0.1 port {}\n",
        user(slot),
        listener_port(slot)
    )
}

pub fn sudoers(owner: &str) -> String {
    let users: Vec<String> = (1..=POOL).map(user).collect();
    let mut out = format!("# Managed by electron-run setup. Remove with electron-run teardown.\n{owner} ALL=({}) NOPASSWD: ALL\n", users.join(","));
    for slot in 1..=POOL {
        out.push_str(&format!(
            "{owner} ALL=(root) NOPASSWD: /sbin/pfctl -a {a} -f {r}, /sbin/pfctl -a {a} -F rules\n",
            a = anchor(slot),
            r = rules_path(slot)
        ));
        out.push_str(&format!(
            "{owner} ALL=(root) NOPASSWD: /bin/launchctl bootstrap system {p}, /bin/launchctl bootout system/{l}, /bin/launchctl print system/{l}\n",
            p = plist_path(slot),
            l = label(slot)
        ));
    }
    out
}

pub struct Runner {
    pub dry_run: bool,
}

impl Runner {
    fn run(&self, program: &str, args: &[&str]) -> Result<String, String> {
        println!("$ {program} {}", args.join(" "));
        if self.dry_run {
            return Ok(String::new());
        }
        let out = waits::output(Command::new(program).args(args), std::time::Duration::from_secs(600)).map_err(|e| format!("{program}: {e}"))?;
        if !out.status.success() {
            return Err(format!("{program} {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn write(&self, path: &str, content: &str, mode: &str) -> Result<(), String> {
        println!("write {path} ({mode})");
        if self.dry_run {
            return Ok(());
        }
        fs::write(path, content).map_err(|e| format!("{path}: {e}"))?;
        self.run("chmod", &[mode, path])?;
        self.run("chown", &["root:wheel", path])?;
        Ok(())
    }
}

pub fn user_exists(name: &str) -> bool {
    waits::output(Command::new("dscl").args([".", "-read", &format!("/Users/{name}")]), std::time::Duration::from_secs(600)).map(|o| o.status.success()).unwrap_or(false)
}

fn taken_uids() -> Vec<u32> {
    let out = waits::output(Command::new("dscl").args([".", "-list", "/Users", "UniqueID"]), std::time::Duration::from_secs(600)).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    out.lines().filter_map(|l| l.split_whitespace().last()?.parse().ok()).collect()
}

pub fn setup(owner: &str, r: &Runner) -> Result<(), String> {
    let mut taken = taken_uids();
    r.run("mkdir", &["-p", STATE_DIR])?;
    r.run("chmod", &["755", STATE_DIR])?;
    for slot in 1..=POOL {
        let name = user(slot);
        if !user_exists(&name) {
            let mut uid = FIRST_UID;
            while taken.contains(&uid) {
                uid += 1;
            }
            taken.push(uid);
            let path = format!("/Users/{name}");
            let uid_s = uid.to_string();
            let real = format!("Mimic run {slot}");
            for (key, value) in [("UserShell", "/bin/zsh"), ("RealName", real.as_str()), ("UniqueID", uid_s.as_str()), ("PrimaryGroupID", "20"), ("NFSHomeDirectory", path.as_str()), ("Password", "*"), ("IsHidden", "1")] {
                r.run("dscl", &[".", "-create", &path, key, value])?;
            }
            r.run("mkdir", &["-p", &path])?;
            r.run("chown", &[&format!("{name}:staff"), &path])?;
            r.run("chmod", &["700", &path])?;
        }
        r.write(&rules_path(slot), &rules(slot), "644")?;
        r.write(&plist_path(slot), &plist(slot), "644")?;
    }
    let staged = "/tmp/mimic-run.sudoers";
    if !r.dry_run {
        fs::write(staged, sudoers(owner)).map_err(|e| format!("{staged}: {e}"))?;
    }
    r.run("visudo", &["-cf", staged])?;
    r.run("install", &["-m", "0440", "-o", "root", "-g", "wheel", staged, SUDOERS])?;
    if !r.dry_run {
        let _ = fs::remove_file(staged);
    }
    Ok(())
}

pub fn teardown(r: &Runner) -> Result<(), String> {
    for slot in 1..=POOL {
        let _ = r.run("pfctl", &["-a", &anchor(slot), "-F", "all"]);
        let _ = r.run("launchctl", &["bootout", &format!("system/{}", label(slot))]);
        let name = user(slot);
        if user_exists(&name) {
            r.run("dscl", &[".", "-delete", &format!("/Users/{name}")])?;
        }
        r.run("rm", &["-rf", &format!("/Users/{name}")])?;
    }
    r.run("rm", &["-rf", STATE_DIR])?;
    r.run("rm", &["-f", SUDOERS])?;
    Ok(())
}

pub fn status() -> String {
    let users: Vec<String> = (1..=POOL).map(|s| format!("{{\"user\":\"{}\",\"exists\":{},\"rules\":{},\"listener_port\":{}}}", user(s), user_exists(&user(s)), Path::new(&rules_path(s)).exists(), listener_port(s))).collect();
    format!("{{\"pool\":[{}],\"sudoers\":{}}}", users.join(","), Path::new(SUDOERS).exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_an_owner_when_the_sudoers_file_is_written_then_it_allows_the_pool_users_and_each_slots_pf_and_launchd_commands_only() {
        let text = sudoers("markus");
        assert!(text.starts_with("# Managed by electron-run setup."));
        assert!(text.contains(&format!("markus ALL=({}) NOPASSWD: ALL", (1..=POOL).map(user).collect::<Vec<_>>().join(","))));
        assert_eq!(text.matches("/sbin/pfctl -a").count(), 2 * POOL as usize, "two pfctl commands per slot");
        assert_eq!(text.matches("launchctl bootstrap system").count(), POOL as usize);
        assert!(!text.contains("NOPASSWD: ALL\nmarkus ALL=(root) NOPASSWD: ALL"), "root is never granted everything");
    }

    #[test]
    fn given_a_slot_when_its_names_are_asked_then_the_user_and_label_carry_the_slot_number() {
        assert!(user(3).ends_with('3') || user(3).contains('3'));
        assert!(label(3).contains('3'));
        assert_ne!(user(1), user(2));
    }

    #[test]
    fn given_two_slots_when_their_listener_ports_are_asked_then_they_differ() {
        assert_ne!(listener_port(1), listener_port(2));
    }
}

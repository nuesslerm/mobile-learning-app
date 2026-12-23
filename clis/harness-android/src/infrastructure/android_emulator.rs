//! The device provider: the SDK emulator as a local process on a GitHub-hosted runner or a Mac, booted by `start-device` and killed by
//! `stop-device`. The host reaches the guest at `emulator-5554` and the guest reaches the host at 10.0.2.2, so the stub host is that address.
//! Linux needs KVM and runs the x86_64 image; a Mac runs the image of its own CPU (arm64 on Apple silicon) on Hypervisor.framework.
use serde_json::{json, Value};
use std::process::{Command, Stdio};

pub const SERIAL: &str = "emulator-5554";
pub const STUB_HOST: &str = "10.0.2.2";
/// The AOSP image, not google_apis: no Gboard (its autocorrect rewrote what the editor tests typed) and no Google apps.
/// Its ABI is picked by the script: x86_64, except arm64-v8a on Apple silicon.
const IMAGE: &str = "system-images;android-34;default;$abi";
pub(super) const EXPO_GO_URL: &str = "https://github.com/expo/expo-go-releases/releases/download/Expo-Go-58.0.5/Expo-Go-58.0.5.apk";

/// The app's backend URLs name tailnet hosts (`leetcode-backend-prod`) that the emulator's own resolver cannot answer (its DNS forwards bare
/// names to the host's stub, which adds no search domain). Every backend port is DNATed to the stub server anyway, so the address is
/// irrelevant: `WF_ANDROID_HOSTS` names point at the host (10.0.2.2) in the device's hosts file.
const HOSTS_STEP: &str = "if [ -n \"${WF_ANDROID_HOSTS:-}\" ]; then\n\
  hosts=\"${RUNNER_TEMP:-/tmp}/android-hosts\"\n\
  { adb -s emulator-5554 shell cat /system/etc/hosts | tr -d '\\r'; echo \"10.0.2.2 $WF_ANDROID_HOSTS\"; } > \"$hosts\"\n\
  adb -s emulator-5554 push \"$hosts\" /data/local/tmp/hosts >/dev/null\n\
  adb -s emulator-5554 shell 'chcon u:object_r:system_file:s0 /data/local/tmp/hosts; mount -o bind /data/local/tmp/hosts /system/etc/hosts || { setenforce 0; mount -o bind /data/local/tmp/hosts /system/etc/hosts; }' || echo 'hosts: the backend names could not be mapped'\n\
  first=\"${WF_ANDROID_HOSTS%% *}\"; adb -s emulator-5554 shell \"ping -c 1 -W 2 $first\" 2>&1 | sed -n 1p\n\
fi\n";

pub fn up_script(w: u32, h: u32, dpi: u32, expo_go: bool) -> String {
    let apps = if expo_go {
        format!(
            "echo 'Preparing Expo Go APK'\n\
apk=\"${{RUNNER_TEMP:-/tmp}}/expo-go.apk\"\n\
[ -s \"$apk\" ] || curl -fsSL --connect-timeout 15 --max-time 120 --retry 3 --retry-max-time 180 --retry-all-errors --retry-delay 5 -o \"$apk\" '{EXPO_GO_URL}'\n\
echo 'Installing Expo Go on the booted emulator'\n\
adb -s {SERIAL} install -r \"$apk\" >/dev/null && echo 'Expo Go installed'\n"
        )
    } else {
        String::new()
    };
    format!(
        "set -eu\n\
SDK=\"${{ANDROID_HOME:-${{ANDROID_SDK_ROOT:-}}}}\"; [ -n \"$SDK\" ] || [ ! -d \"$HOME/Library/Android/sdk\" ] || SDK=\"$HOME/Library/Android/sdk\"\n\
[ -n \"$SDK\" ] || {{ echo 'ANDROID_HOME is not set'; exit 1; }}\n\
os=$(uname -s); abi=x86_64; if [ \"$os\" = Darwin ] && [ \"$(uname -m)\" = arm64 ]; then abi=arm64-v8a; fi\n\
export PATH=\"$SDK/cmdline-tools/latest/bin:$SDK/platform-tools:$SDK/emulator:$PATH\"\n\
if adb -s {SERIAL} get-state >/dev/null 2>&1; then echo '{SERIAL} already up'; {apps}exit 0; fi\n\
if [ \"$os\" = Darwin ]; then accel='-accel auto -gpu auto'; else accel='-no-window -accel on -gpu swiftshader_indirect'; [ -w /dev/kvm ] || {{ echo 'KVM is not writable here'; ls -l /dev/kvm; exit 1; }}; fi\n\
if ! command -v emulator >/dev/null || [ ! -d \"$SDK/system-images/android-34/default/$abi\" ]; then\n\
  yes | sdkmanager --licenses >/dev/null 2>&1 || true\n\
  sdkmanager --install emulator platform-tools \"{IMAGE}\" >/dev/null\n\
fi\n\
export ANDROID_AVD_HOME=\"$HOME/.android/avd\"; mkdir -p \"$ANDROID_AVD_HOME\"\n\
echo no | avdmanager create avd -n wf -k \"{IMAGE}\" -d pixel_2 --force >/dev/null\n\
ini=\"$ANDROID_AVD_HOME/wf.avd/config.ini\"\n\
for kv in hw.lcd.width={w} hw.lcd.height={h} hw.lcd.density={dpi} hw.ramSize=3072 disk.dataPartition.size=2G; do key=\"${{kv%%=*}}\"; sed -i.bak \"/^$key=/d\" \"$ini\"; rm -f \"$ini.bak\"; echo \"$kv\" >> \"$ini\"; done\n\
log=\"${{RUNNER_TEMP:-/tmp}}/emulator.log\"\n\
launch=nohup; command -v setsid >/dev/null && launch='setsid nohup'\n\
$launch emulator -avd wf -no-snapshot -no-boot-anim $accel -cores 2 -memory 3072 > \"$log\" 2>&1 &\n\
echo $! > \"${{RUNNER_TEMP:-/tmp}}/emulator.pid\"\n\
t0=$(date +%s)\n\
adb wait-for-device\n\
until [ \"$(adb -s {SERIAL} shell getprop sys.boot_completed 2>/dev/null | tr -d '\\r')\" = 1 ]; do\n\
  [ $(( $(date +%s) - t0 )) -gt 900 ] && {{ echo 'no boot after 900 s'; tail -30 \"$log\"; exit 1; }}\n\
  sleep 3\n\
done\n\
# adbd restarts as the boot completes and can close the connection under the command (\"unable to connect for root: closed\"): root is asked for again\n\
for _ in 1 2 3 4 5; do adb -s {SERIAL} root >/dev/null 2>&1 && break; sleep 2; adb -s {SERIAL} wait-for-device; done\n\
sleep 3; adb -s {SERIAL} wait-for-device\n\
[ \"$(adb -s {SERIAL} shell id -u | tr -d '\\r')\" = 0 ] || {{ echo 'adb did not become root on {SERIAL}'; exit 1; }}\n\
adb -s {SERIAL} shell wm size {w}x{h}; adb -s {SERIAL} shell wm density {dpi}\n\
{HOSTS_STEP}\
echo \"{SERIAL} up {w}x{h}@{dpi} after $(( $(date +%s) - t0 )) s\"\n\
{apps}"
    )
}

pub fn down_script() -> String {
    format!(
        "adb -s {SERIAL} emu kill >/dev/null 2>&1 || true\n\
pid=$(cat \"${{RUNNER_TEMP:-/tmp}}/emulator.pid\" 2>/dev/null || true)\n\
[ -n \"$pid\" ] && kill \"$pid\" >/dev/null 2>&1 || true\n\
echo '{SERIAL} down'\n"
    )
}

/// Runs a lifecycle script here, its output on stderr.
pub fn run_local(verb: &str, script: &str) -> Result<(), String> {
    let path = std::env::temp_dir().join(format!("wf-android-emulator-{verb}-{}.sh", std::process::id()));
    std::fs::write(&path, script).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    // Boot alone permits 15 minutes; the start deadline also covers SDK download and Expo Go installation.
    let deadline = if verb == "start-device" { 1200 } else { 120 };
    let status = waits::status(Command::new("bash").arg(&path).stdout(Stdio::inherit()), std::time::Duration::from_secs(deadline));
    let _ = std::fs::remove_file(&path);
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("the {verb} script exited {} (its output is above, on stderr)", s.code().unwrap_or(1))),
        Err(e) => Err(format!("the {verb} script did not finish: {e}")),
    }
}

/// `list-devices` for this provider, in the neutral shape the CI health step reads: booted, the activity service, the provider.
pub fn device() -> Result<Option<Value>, String> {
    let adb = |args: &[&str]| waits::output(Command::new("adb").args(["-s", SERIAL]).args(args).stdin(Stdio::null()), std::time::Duration::from_secs(600)).map(|o| String::from_utf8_lossy(&o.stdout).to_string());
    let state = adb(&["get-state"]).map_err(|e| format!("cannot run adb: {e}"))?;
    if state.trim() != "device" {
        return Ok(None);
    }
    let booted = adb(&["shell", "getprop", "sys.boot_completed"]).unwrap_or_default().trim() == "1";
    let activity = adb(&["shell", "service", "check", "activity"]).unwrap_or_default().contains("found");
    Ok(Some(json!({ "name": SERIAL, "provider": "emulator", "serial": SERIAL, "boot": { "completed": booted, "activityService": activity } })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_the_emulator_provider_when_the_start_script_is_built_then_it_boots_the_one_serial_at_the_requested_screen() {
        let s = up_script(480, 1040, 213, true);
        assert!(s.contains("hw.lcd.width=480") && s.contains("wm size 480x1040"), "{s}");
        assert!(s.contains("emulator-5554") && s.contains("Expo Go installed"), "{s}");
    }

    #[test]
    fn given_the_start_script_when_it_is_built_then_it_maps_the_named_backend_hosts_to_the_host_only_when_asked() {
        let s = up_script(480, 1040, 213, false);
        assert!(s.contains("if [ -n \"${WF_ANDROID_HOSTS:-}\" ]"), "{s}");
        assert!(s.contains("10.0.2.2 $WF_ANDROID_HOSTS") && s.contains("mount -o bind /data/local/tmp/hosts /system/etc/hosts"), "{s}");
    }

    #[test]
    fn given_a_mac_when_the_start_script_is_built_then_it_needs_no_kvm_and_boots_the_image_of_its_own_cpu() {
        let s = up_script(480, 1040, 213, false);
        assert!(s.contains("uname -s") && s.contains("abi=arm64-v8a") && s.contains("-accel auto") && !s.contains("-avd wf -no-window"), "{s}");
        assert!(s.contains("\"system-images;android-34;default;$abi\"") && s.contains("$HOME/Library/Android/sdk"), "{s}");
        assert!(s.contains("[ \"$os\" = Darwin ]") && s.contains("command -v setsid") && s.contains("sed -i.bak"), "{s}");
    }

    #[test]
    fn given_no_expo_go_when_the_start_script_is_built_then_it_installs_no_app() {
        assert!(!up_script(480, 1040, 213, false).contains("expo-go"));
    }

    #[test]
    fn given_the_stop_script_when_read_then_it_kills_the_emulator_by_serial_and_pid() {
        let s = down_script();
        assert!(s.contains("emu kill") && s.contains("emulator.pid"));
    }
}

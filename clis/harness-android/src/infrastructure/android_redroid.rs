pub const SERIAL: &str = "127.0.0.1:5556";
const NAME: &str = "wf-perf-redroid";
const IMAGE: &str = "redroid/redroid@sha256:68ae34dfbdb1000687d89691f12b9e17daa1b5c3ce528ada7e9d007090daab86";

pub fn up_script(expo_go: bool) -> String {
    let install = if expo_go {
        format!(
            "apk=\"${{RUNNER_TEMP:-/tmp}}/expo-go.apk\"\n\
             curl --fail --location --retry 2 -o \"$apk\" '{}'\n\
             adb -s {SERIAL} install -r \"$apk\" >/dev/null",
            super::android_emulator::EXPO_GO_URL,
        )
    } else {
        String::new()
    };
    format!(
        r#"set -eu
test "$(uname -s)" = Linux || {{ echo 'redroid requires a Linux host'; exit 1; }}
command -v adb >/dev/null || {{ echo 'adb is required to boot redroid'; exit 1; }}
sudo -n modprobe binder_linux devices="binder,hwbinder,vndbinder"
docker run --name {NAME} --detach --rm --privileged --cpus=2 --memory=3g \
  -p {SERIAL}:5555 {IMAGE} androidboot.use_memfd=true androidboot.redroid_gpu_mode=guest \
  androidboot.redroid_width=720 androidboot.redroid_height=1280 androidboot.redroid_dpi=320 androidboot.redroid_fps=60
deadline=$((SECONDS + 180))
until adb connect {SERIAL} >/dev/null 2>&1 && \
  [ "$(adb -s {SERIAL} shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && \
  adb -s {SERIAL} shell service check activity | grep -q 'found'; do
  if [ "$SECONDS" -ge "$deadline" ]; then
    adb devices -l >&2
    adb -s {SERIAL} shell getprop sys.boot_completed >&2 || true
    docker logs --tail 100 {NAME} >&2 || true
    echo 'redroid did not reach Android boot completion' >&2
    exit 1
  fi
  sleep 2
done
{install}
"#,
    )
}

pub fn down_script() -> String {
    format!("adb disconnect {SERIAL} >/dev/null 2>&1 || true\nif docker container inspect {NAME} >/dev/null 2>&1; then docker rm -f {NAME}; fi\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_redroid_with_expo_go_when_constructing_the_lifecycle_then_it_pins_the_image_and_binds_adb_to_loopback() {
        let start = up_script(true);
        assert!(start.contains("127.0.0.1:5556:5555"));
        assert!(start.contains("redroid/redroid@sha256:"));
        assert!(start.contains("androidboot.redroid_fps=60"));
        assert!(start.contains("install -r"));
        assert!(down_script().contains(NAME));
    }
}

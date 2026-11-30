(() => {
  if (!document.body?.innerText.includes("conductor-fixture")) return false;

  const probe = window.__wfConductorBootstrapProbe;
  if (probe?.error) throw new Error(probe.error);
  if (probe) return probe.done;

  const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  window.__wfConductorBootstrapProbe = {done: false};
  (async () => {
    const db = await bridge.invoke("get_db_uri", {});
    await bridge.invoke("plugin:sql|select", {
      db,
      query: "SELECT key, value FROM settings WHERE key IN (?, ?, ?)",
      values: ["internal_settings_enabled", "internal_settings_use_defaults", "internal_stall_trace_export"],
    });
    await bridge.invoke("read_availability_records", {});
    const command = "xcodebuild -license check 2>&1";
    await bridge.invoke("execute_shell_command", {command, resourceCommand: command, shell: "/bin/zsh", noRcs: true});
    window.__wfConductorBootstrapProbe.done = true;
  })().catch(error => {
    window.__wfConductorBootstrapProbe.error = String(error);
  });
  return false;
})()

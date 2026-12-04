(() => {
  const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  if (!bridge?.invoke || !document.body) return false;
  if (window.wfTerminalAttachmentReady) return true;
  const state = window.wfTerminalAttachmentReady = {sent: false, cached: false, refreshed: false};
  const invoke = bridge.invoke;
  bridge.invoke = async function (command, args, options) {
    const isSqlWrite = command === "plugin:sql|execute";
    if (isSqlWrite && args?.query?.startsWith("INSERT OR IGNORE INTO session_messages_outbox (")) {
      state.sent = true;
    }
    const result = await invoke.call(this, command, args, options);
    if (state.sent && isSqlWrite && args?.db === "sqlite:cache.db"
        && args.query?.startsWith("INSERT INTO client_cache_session_state (") && args.values?.[1] >= 7) {
      // Offset 7 includes both checkpoint events from the fixture turn.
      state.cached = true;
    }
    if (state.sent && command === "execute_shell_command"
        && args?.resourceCommand?.endsWith("diff -M --no-ext-diff --no-textconv HEAD --name-status")) {
      state.refreshed = true;
    }
    if (state.cached && state.refreshed) document.body.setAttribute("data-wf-terminal-attachment-ready", "");
    return result;
  };
  return true;
})()

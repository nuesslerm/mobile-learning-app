(() => {
  const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  const invoke = bridge.invoke;
  const queued = new Map();
  let seeded = false;
  bridge.invoke = async function (command, args, rest) {
    if (command === "plugin:clipboard-manager|write_text") {
      if (args.text !== "Discard this failed message." || document.body.dataset.wfQueueClipboard) {
        throw new Error("Unexpected clipboard write in the failed queue fixture");
      }
      document.body.dataset.wfQueueClipboard = args.text;
      return null;
    }
    const result = await invoke.call(this, command, args, rest);
    if (command !== "plugin:sql|execute") return result;
    const sql = args.query.trim();
    if (sql.startsWith("INSERT OR IGNORE INTO session_messages_outbox (")) {
      const [id, chat, delivery] = args.values;
      const prompt = JSON.parse(delivery).message;
      if (prompt === "Resume this queued message." || prompt === "Discard this failed message.") {
        queued.set(id, chat);
      }
    }
    if (!seeded && sql.startsWith("INSERT OR REPLACE INTO session_messages_outbox_state (") && args.values[1]) {
      if (queued.size !== 2 || [...queued.values()].some(chat => chat !== args.values[0])) {
        throw new Error("The failing outbox entries must belong to the paused chat");
      }
      seeded = true;
      for (const id of queued.keys()) {
        await invoke.call(this, command, {...args,
          query: "UPDATE session_messages_outbox SET state = ? WHERE message_id = ?",
          values: ["failed", id],
        }, rest);
      }
      document.body.dataset.wfQueueFailure = "seeded";
    }
    return result;
  };
  return true;
})()

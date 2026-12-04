(() => {
  const marker = window.__wfSeededIdentityReads;
  if (marker?.error) throw new Error(marker.error);
  if (marker) return marker.done;
  const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  if (!bridge?.invoke) return false;
  const state = window.__wfSeededIdentityReads = {done: false};
  const query = "SELECT local_id, server_id\n         FROM identity_associations\n         WHERE local_id IN (?)";
  const identities = Promise.all(__IDENTITIES__.map(id => bridge.invoke("plugin:sql|select", {
    db: "sqlite:conductor.db", query, values: [id],
  })));
  const workspaceId = __WORKSPACE__;
  (async () => {
    const rows = await identities;
    if (rows.some(result => result.length !== 0)) throw new Error("Unexpected seeded workspace identity mapping");
    if (workspaceId) {
      const workspace = await bridge.invoke("plugin:sql|select", {
        db: "sqlite:conductor.db",
        query: `SELECT w.*, w.project_id as repository_id, r.root_path, r.name as repo_name, COALESCE(r.storage_version, 1) as storage_version, COALESCE(w.unread, 0) as unread, identity_associations.server_id as identity_server_id
         FROM workspaces w
         JOIN repos r ON w.project_id = r.id
         LEFT JOIN identity_associations ON identity_associations.local_id = w.local_id
         WHERE (hosting_server_url IS NULL OR hosting_server_url = '' OR hosting_server_url = '/') AND (root_ownership IS NULL OR root_ownership != 'external') AND w.local_id IN (?)`,
        values: [workspaceId],
      });
      if (workspace.length !== 1 || workspace[0].local_id !== workspaceId) throw new Error("Missing seeded workspace");
      const cached = await bridge.invoke("plugin:sql|select", {
        db: "sqlite:cache.db",
        query: `SELECT w.*, '' as root_path, '' as repo_name, 1 as storage_version, COALESCE(w.unread, 0) as unread, identity_associations.server_id as identity_server_id
         FROM workspaces w
         LEFT JOIN identity_associations ON identity_associations.local_id = w.local_id WHERE w.local_id IN (?)`,
        values: [workspaceId],
      });
      if (cached.length > 1 || cached.some(row => row.local_id !== workspaceId)) throw new Error("Unexpected cached workspace");
      for (const id of __SESSIONS__) {
        const sessions = await bridge.invoke("plugin:sql|select", {
          db: "sqlite:conductor.db",
          query: `SELECT * FROM sessions WHERE (id IN (?)) AND NOT EXISTS (
    SELECT 1 FROM workspaces
    WHERE workspaces.local_id = sessions.workspace_id
      AND (hosting_server_url IS NOT NULL AND hosting_server_url != '' AND hosting_server_url != '/')
)`,
          values: [id],
        });
        if (sessions.length !== 1 || sessions[0].id !== id) throw new Error("Missing seeded chat");
        const cachedSessions = await bridge.invoke("plugin:sql|select", {
          db: "sqlite:cache.db", query: "SELECT * FROM sessions WHERE id IN (?)", values: [id],
        });
        if (cachedSessions.length > 1 || cachedSessions.some(row => row.id !== id)) throw new Error("Unexpected cached chat");
        const unread = await bridge.invoke("plugin:sql|select", {
          db: "sqlite:cache.db",
          query: "SELECT session_id FROM window_session_state WHERE is_unread = 1 AND session_id IN (SELECT value FROM json_each(?))",
          values: [JSON.stringify([id])],
        });
        if (unread.length !== 0) throw new Error("Unexpected unread seeded chat");
      }
      await bridge.invoke("read_availability_records", {});
    }
    state.done = true;
  })().catch(error => {state.error = String(error);});
  return false;
})()

(() => {
  const marker = window.__wfSeededIdentityReads;
  if (marker?.error) throw new Error(marker.error);
  if (marker) return marker.done;
  const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  if (!bridge?.invoke) return false;
  const state = window.__wfSeededIdentityReads = {done: false};
  const query = "SELECT local_id, server_id\n         FROM identity_associations\n         WHERE local_id IN (?)";
  Promise.all(__IDENTITIES__.map(id => bridge.invoke("plugin:sql|select", {
    db: "sqlite:conductor.db", query, values: [id],
  }))).then(rows => {
    if (rows.some(result => result.length !== 0)) throw new Error("Unexpected seeded workspace identity mapping");
    state.done = true;
  }).catch(error => {state.error = String(error);});
  return false;
})()

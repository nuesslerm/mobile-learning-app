(() => {
  const bridge = window.__CONDUCTOR_DESKTOP_INTERNALS__;
  const origin = new URLSearchParams(location.search).get("wfFixtureAccount");
  if (!bridge?.invoke || !document.body || !/^http:\/\/127\.0\.0\.1:\d+$/.test(origin)) return false;
  if (document.body.dataset.wfLoadoutOpened !== undefined) return true;

  const expected = new URL("/loadout/fx123", origin).href;
  const invoke = bridge.invoke;
  const fetchFromRenderer = window.fetch.bind(window);
  window.fetch = function(input, init) {
    const url = new URL(input instanceof Request ? input.url : input, location.href);
    if (url.pathname === "/api/loadouts" && url.origin !== origin) {
      return Promise.reject(new Error("Loadout sharing must stay on the fixture origin"));
    }
    return fetchFromRenderer(input, init);
  };
  document.body.dataset.wfLoadoutOpened = "false";
  bridge.invoke = async function(command, args, options) {
    if (command === "plugin:opener|open_url" || command === "plugin:shell|open") {
      if ((args?.url ?? args?.path) !== expected) {
        document.body.dataset.wfLoadoutOpened = "invalid";
        throw new Error("Unexpected loadout share link");
      }
      const response = await fetchFromRenderer(expected);
      if (!response.ok || (await response.json()).fixture !== "loadout share page") {
        throw new Error("The fixture share page did not answer");
      }
      document.body.dataset.wfLoadoutOpened = "true";
      return null;
    }
    return invoke.call(this, command, args, options);
  };
  return true;
})()

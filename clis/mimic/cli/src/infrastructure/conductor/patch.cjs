const fs = require("node:fs");
const path = require("node:path");
const exitOffscreenFixture = require("./offscreen-errors.cjs");

function replaceOnce(content, original, replacement) {
  const offset = content.indexOf(original);
  if (offset === -1 || content.indexOf(original, offset + original.length) !== -1) {
    throw new Error("Pinned Conductor asset does not match");
  }
  return content.slice(0, offset) + replacement + content.slice(offset + original.length);
}

const source = process.argv[2];
const main = path.join(source, "main.cjs");
const edits = [
  ["const home = import_node_os3.default.homedir();",
   `const home = process.env.WF_CONDUCTOR_PROFILE_ROOT;
  if (!home || !import_node_path5.default.isAbsolute(home)) throw new Error("Missing fixture profile");`],
  ["      ...restored === void 0 ? {} : { center: false },",
   `      ...restored === void 0 ? {} : { center: false },
      ...process.env.WF_CONDUCTOR_OFFSCREEN_PROOF ? { show: false } : {},`],
  ["        preload: withPreload ? this.options.preloadPath : void 0,",
   `        preload: withPreload ? this.options.preloadPath : void 0,
        ...process.env.WF_CONDUCTOR_OFFSCREEN_PROOF ? { offscreen: true, backgroundThrottling: false } : {},`],
  ['    window2.once("ready-to-show", () => window2.show());',
   `    const offscreenProof = process.env.WF_CONDUCTOR_OFFSCREEN_PROOF;
    if (offscreenProof) {
      window2.webContents.once("paint", (_event, _dirty, image) => {
        require("node:fs").writeFileSync(offscreenProof, JSON.stringify({
          windowVisible: window2.isVisible(),
          bitmap: image.getSize(),
          offscreen: window2.webContents.isOffscreen()
        }));
      });
    } else {
      window2.once("ready-to-show", () => window2.show());
    }`],
  ['    console.error("[native-server] failed to start:", error51);',
   `    console.error("[native-server] failed to start:", error51);
    if (exitOffscreenFixture("Conductor fixture native server failed to start", getErrorMessage(error51), quit)) return;`],
  ['    console.error("Failed to start:", error51);',
   `    console.error("Failed to start:", error51);
    if (exitOffscreenFixture("Conductor fixture startup failed", getErrorMessage(error51), quit)) return;`],
  ["    if (restored?.maximized === true) {",
   "    if (!process.env.WF_CONDUCTOR_OFFSCREEN_PROOF && restored?.maximized === true) {"],
  ["    if (restored?.fullscreen === true) {",
   "    if (!process.env.WF_CONDUCTOR_OFFSCREEN_PROOF && restored?.fullscreen === true) {"],
  ["window2.loadURL(url2.toString())",
   `if (process.env.WF_CONDUCTOR_ACCOUNT_ORIGIN) {
      url2.searchParams.set("wfFixtureAccount", process.env.WF_CONDUCTOR_ACCOUNT_ORIGIN);
    }
    window2.loadURL(url2.toString())`],
  ...["open", "save"].map((kind) => {
    const handler = `"plugin:dialog|${kind}": async (context) => {`;
    return [handler, `${handler}
      if (process.env.WF_CONDUCTOR_BLOCK_FILE_DIALOGS === "1") return null;`];
  }),
  ["function focusMainWindow() {",
   `function focusMainWindow() {
  if (process.env.WF_CONDUCTOR_OFFSCREEN_PROOF) return;`],
  ["function registerDeepLinkScheme() {",
   `function registerDeepLinkScheme() {
  if (isIsolatedTestMode()) return;`],
  ['"conductor-native-server");\n  }\n  return process.env.CONDUCTOR_NATIVE_SERVER_PATH',
   '"wf-conductor-native");\n  }\n  return process.env.CONDUCTOR_NATIVE_SERVER_PATH'],
  ["      if (!response.ok && isRunning(child)) {",
   `      if (response.ok && process.env.WF_CONDUCTOR_MODE !== "reference" && isRunning(child)) {
        child.kill("SIGTERM");
      }
      if (!response.ok && isRunning(child)) {`],
  [`CONDUCTOR_APP_DATA_DIR: paths.appData,
    CONDUCTOR_APP_CONFIG_DIR: paths.appConfig,
    CONDUCTOR_APP_LOG_DIR: paths.appLog,`,
   `CONDUCTOR_APP_DATA_DIR: process.env.WF_CONDUCTOR_NATIVE_ROOT,
    CONDUCTOR_APP_CONFIG_DIR: process.env.WF_CONDUCTOR_NATIVE_ROOT,
    CONDUCTOR_APP_LOG_DIR: process.env.WF_CONDUCTOR_NATIVE_ROOT,`],
  ["function reportNativeServerFailure(message) {",
   `${exitOffscreenFixture.toString()}
function reportNativeServerFailure(message) {
  if (exitOffscreenFixture("Conductor fixture native server could not recover", message, quit)) return;`],
];

let content = fs.readFileSync(main, "utf8");
for (const [original, replacement] of edits) {
  content = replaceOnce(content, original, replacement);
}
fs.writeFileSync(main, content);

const renderers = fs.readdirSync(source, { recursive: true })
  .filter((entry) => path.basename(entry) === "main-NUpOzpAs.js");
if (renderers.length !== 1) throw new Error("Pinned Conductor renderer asset does not match");
const renderer = path.join(source, renderers[0]);
fs.writeFileSync(renderer, replaceOnce(fs.readFileSync(renderer, "utf8"),
  "conductorProxyUrl:V3,",
  String.raw`conductorProxyUrl:(/^http:\/\/127\.0\.0\.1:\d+$/.test(new URLSearchParams(location.search).get("wfFixtureAccount") ?? "") ? new URLSearchParams(location.search).get("wfFixtureAccount") : V3),`));

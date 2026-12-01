import {readFile} from "node:fs/promises";
const delay = () => new Promise(resolve => setTimeout(resolve, 100));
const readyBy = Date.now() + 45000;
let port;
while (!port && Date.now() < readyBy) {
  try {
    port = (await readFile(process.argv[2], "utf8")).split("\n")[0];
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
  }
  if (!port) await delay();
}
if (!/^\d+$/.test(port) || Number(port) < 1 || Number(port) > 65535) throw new Error("Missing renderer port");
const origin = new URL("http://127.0.0.1:" + port);
const deadline = Date.now() + 10000;
let target;
while (!target && Date.now() < deadline) {
  const targets = await (await fetch(new URL("/json/list", origin), {signal: AbortSignal.timeout(1000)})).json();
  target = targets.find(row => row.type === "page" && row.url.startsWith("tauri://localhost/"));
  if (!target) await delay();
}
if (!target) throw new Error("Missing isolated Conductor page");
const endpoint = new URL(target.webSocketDebuggerUrl);
if (endpoint.protocol !== "ws:" || endpoint.host !== origin.host) throw new Error("Expected loopback browser target");
const socket = new WebSocket(endpoint);
await new Promise((resolve, reject) => {
  socket.addEventListener("open", resolve, {once: true});
  socket.addEventListener("error", reject, {once: true});
});
let request = 0;
async function call(method, params) {
  const id = ++request;
  return await new Promise((resolve, reject) => {
    const receive = ({data}) => {
      const reply = JSON.parse(data);
      if (reply.id !== id) return;
      socket.removeEventListener("message", receive);
      if (reply.error) reject(new Error(reply.error.message));
      else resolve(reply.result);
    };
    socket.addEventListener("message", receive);
    socket.send(JSON.stringify({id, method, params}));
  });
}
async function waitFor(expression) {
  const deadline = Date.now() + 20000;
  while (Date.now() < deadline) {
    const reply = await call("Runtime.evaluate", {expression, returnByValue: true});
    if (reply.result.value) return;
    await delay();
  }
  throw new Error("The mapper chat did not reach the expected keyboard state");
}
async function key(code, key, keyCode, modifiers = 0) {
  const params = {code, key, modifiers, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode};
  await call("Input.dispatchKeyEvent", {type: "rawKeyDown", ...params});
  await call("Input.dispatchKeyEvent", {type: "keyUp", ...params});
}

const search = `document.querySelector("input[placeholder='Find in messages and thinking']")`;
try {
  await waitFor(`document.body.innerText.includes("Send the two synthetic stream segments.") && document.body.innerText.includes("Fixture stream: second segment.")`);
  await key("KeyF", "f", 70, 4);
  await waitFor(`${search}?.value === "segmentzzzdismiss"`);
  await key("Escape", "Escape", 27);
  await waitFor(`!${search}`);
} finally {
  socket.close();
}

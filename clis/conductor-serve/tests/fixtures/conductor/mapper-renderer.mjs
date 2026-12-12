import {readFile} from "node:fs/promises";
const delay = () => new Promise(resolve => setTimeout(resolve, 100));

export async function connectRenderer(portFile) {
  const readyBy = Date.now() + 45000;
  let port;
  while (!port && Date.now() < readyBy) {
    try {
      port = (await readFile(portFile, "utf8")).split("\n")[0];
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
    try {
      const response = await fetch(new URL("/json/list", origin), {signal: AbortSignal.timeout(1000)});
      const targets = await response.json();
      target = targets.find(row => row.type === "page" && row.url.startsWith("tauri://localhost/"));
    } catch (error) {
      if (error.name !== "TimeoutError" && error.cause?.code !== "ECONNREFUSED") throw error;
      if (Date.now() >= deadline) throw error;
    }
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
  async function waitFor(expression, timeoutMs = 20000) {
    const reply = await call("Runtime.evaluate", {
      expression: `new Promise(resolve => {
        const deadline = performance.now() + ${timeoutMs};
        const look = () => {
          if (${expression}) resolve(true);
          else if (performance.now() > deadline) resolve(false);
          else requestAnimationFrame(look);
        };
        look();
      })`,
      awaitPromise: true,
      returnByValue: true,
    });
    if (reply.exceptionDetails) throw new Error("Cannot read the fixture renderer state");
    if (!reply.result.value) throw new Error("The mapper chat did not reach the expected renderer state");
  }
  async function evaluate(expression) {
    const reply = await call("Runtime.evaluate", {expression, returnByValue: true});
    if (reply.exceptionDetails) throw new Error("Cannot read the fixture renderer state");
    return reply.result.value;
  }
  return {call, waitFor, evaluate, close: () => socket.close()};
}

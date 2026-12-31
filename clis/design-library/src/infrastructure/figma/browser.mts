// The browser `wf design publish` drives, run by Node (which strips the types) inside a Linux container: a windowed Chromium on a screen of its
// own (Figma refuses a headless one), so no window can reach the owner's screen. It answers one JSON line for each line
// asked: state, click, type, where, quit. With VIEW set the screen is also served to a web viewer, for one sign-in.
import { spawn, execFileSync, type ChildProcess } from 'node:child_process';
import { readdirSync, rmSync } from 'node:fs';
import { createInterface } from 'node:readline';

const [url, width = '1600', height = '1200'] = process.argv.slice(2);
const PORT = 9222;
const STARTED_MS = 60_000;
const CALL_MS = 30_000;
const QUIT_MS = 30_000;
const NAMED = new Set(['InlineTextBox', 'none', 'generic']);

type Json = Record<string, any>;

const say = (line: Json) => process.stdout.write(`${JSON.stringify(line)}\n`);
const run = (program: string, args: string[], env: Record<string, string> = {}) => spawn(program, args, { stdio: 'ignore', env: { ...process.env, ...env } });

// The first line `readable` gives that `wanted` accepts: a server says when it listens. Refused when `within` passes first.
function said<T>(readable: NodeJS.ReadableStream, what: string, within: number, wanted: (line: string) => T | undefined | false): Promise<T> {
  return new Promise((found, refuse) => {
    AbortSignal.timeout(within).addEventListener('abort', () => refuse(new Error(`${what} did not start within ${within} ms`)));
    createInterface({ input: readable }).on('line', (line: string) => {
      const got = wanted(line);
      if (got) found(got);
    });
  });
}

const listed = async (path: string): Promise<any> => (await fetch(`http://127.0.0.1:${PORT}${path}`, { signal: AbortSignal.timeout(CALL_MS) })).json();

function chromium(): string {
  const root = process.env.BROWSERS as string;
  const build = readdirSync(root).find((name) => /^chromium-\d+$/.test(name));
  const folder = build && readdirSync(`${root}/${build}`).find((name) => name.startsWith('chrome-linux'));
  if (!folder) throw new Error(`no Chromium under ${root}`);
  return `${root}/${build}/${folder}/chrome`;
}

function viewer() {
  const packages = ['x11vnc', 'novnc', 'websockify', 'openbox'];
  execFileSync('sh', ['-c', `apt-get update -qq && apt-get install -y -qq --no-install-recommends ${packages.join(' ')}`], { stdio: 'ignore', env: { ...process.env, DEBIAN_FRONTEND: 'noninteractive' } });
  run('openbox', []);
  run('x11vnc', ['-display', process.env.DISPLAY as string, '-forever', '-shared', '-nopw', '-rfbport', '5900', '-quiet']);
  run('websockify', ['--web', '/usr/share/novnc', process.env.VIEW as string, 'localhost:5900']);
}

// One connection to a debugging address: `send` answers with the method's result.
async function connected(address: string) {
  const socket = new WebSocket(address);
  await new Promise<unknown>((open, refuse) => {
    socket.addEventListener('open', open);
    socket.addEventListener('error', () => refuse(new Error(`cannot connect to ${address}`)));
  });
  const waiting = new Map<number, { answer: (result: any) => void; refuse: (why: Error) => void }>();
  let last = 0;
  socket.addEventListener('message', (event: MessageEvent) => {
    const answer = JSON.parse(event.data);
    const asked = waiting.get(answer.id);
    if (!asked) return;
    waiting.delete(answer.id);
    if (answer.error) asked.refuse(new Error(answer.error.message));
    else asked.answer(answer.result);
  });
  const send = (method: string, params: Json = {}): Promise<any> =>
    new Promise((answer, refuse) => {
      last += 1;
      waiting.set(last, { answer, refuse });
      socket.send(JSON.stringify({ id: last, method, params }));
    });
  return { send, close: () => socket.close() };
}

// The page as its accessibility tree says it: a line per named thing, and a ref for each to click or type into.
function outlined(nodes: Json[]) {
  const byId = new Map(nodes.map((node) => [node.nodeId, node]));
  const lines: string[] = [];
  const refs: { role: string; name: string; ref: string }[] = [];
  const walk = (node: Json, depth: number) => {
    const role = node.role?.value ?? '';
    const name = node.name?.value ?? '';
    const shown = !node.ignored && role && !NAMED.has(role) && (name || role !== 'StaticText');
    if (shown) {
      lines.push(`${'  '.repeat(depth)}- ${role.toLowerCase()} "${name}"`);
      if (name && node.backendDOMNodeId) refs.push({ role: role.toLowerCase(), name, ref: String(node.backendDOMNodeId) });
    }
    for (const child of node.childIds ?? []) if (byId.has(child)) walk(byId.get(child) as Json, shown ? depth + 1 : depth);
  };
  for (const root of nodes.filter((node) => !node.parentId)) walk(root, 0);
  return { outline: lines.join('\n'), refs };
}

async function tools(chrome: ChildProcess, address: string): Promise<Record<string, (args: Json) => Promise<Json>>> {
  let page: Awaited<ReturnType<typeof connected>> | undefined;
  const attached = async () => {
    if (page) return page;
    const tabs = await listed('/json/list');
    const tab = tabs.find((one: Json) => one.type === 'page' && one.url.startsWith('http')) ?? tabs.find((one: Json) => one.type === 'page');
    if (!tab) throw new Error('the browser shows no page');
    page = await connected(tab.webSocketDebuggerUrl);
    await page.send('Accessibility.enable');
    return page;
  };
  const middle = async (ref: string) => {
    const at = await attached();
    const backendNodeId = Number(ref);
    await at.send('DOM.scrollIntoViewIfNeeded', { backendNodeId });
    const [x1, y1, , , x3, y3] = (await at.send('DOM.getBoxModel', { backendNodeId })).model.border;
    return { x: (x1 + x3) / 2, y: (y1 + y3) / 2 };
  };
  return {
    where: async () => ({ urls: (await listed('/json/list')).filter((one: Json) => one.type === 'page').map((one: Json) => one.url) }),
    state: async () => {
      const at = await attached();
      const { nodes } = await at.send('Accessibility.getFullAXTree');
      const { result } = await at.send('Runtime.evaluate', { expression: 'location.href' });
      return { ...outlined(nodes), page: { url: result.value } };
    },
    click: async ({ ref }) => {
      const point = await middle(ref);
      const at = await attached();
      await at.send('Input.dispatchMouseEvent', { type: 'mouseMoved', ...point });
      for (const type of ['mousePressed', 'mouseReleased']) await at.send('Input.dispatchMouseEvent', { type, ...point, button: 'left', clickCount: 1 });
      return { clicked: ref };
    },
    type: async ({ ref, text }) => {
      const at = await attached();
      await at.send('DOM.focus', { backendNodeId: Number(ref) });
      await at.send('Input.dispatchKeyEvent', { type: 'keyDown', key: 'a', code: 'KeyA', windowsVirtualKeyCode: 65, modifiers: 2, commands: ['selectAll'] });
      await at.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'a', code: 'KeyA', windowsVirtualKeyCode: 65, modifiers: 2 });
      await at.send('Input.insertText', { text });
      return { typed: text.length };
    },
    // Closed through the browser itself, so it saves its cookies; the process is gone before this answers.
    quit: async () => {
      const gone = new Promise((done) => chrome.once('exit', done));
      const browser = await connected(address);
      await browser.send('Browser.close').catch(() => undefined);
      const late = setTimeout(() => chrome.kill('SIGKILL'), QUIT_MS);
      await gone;
      clearTimeout(late);
      return { quit: true };
    },
  };
}

async function main() {
  process.env.DISPLAY = ':99';
  // The screen writes its number to the descriptor it is given once it takes connections.
  const screen = spawn('Xvfb', [':99', '-screen', '0', `${width}x${height}x24`, '-nolisten', 'tcp', '-displayfd', '3'], { stdio: ['ignore', 'ignore', 'ignore', 'pipe'] });
  await said(screen.stdio[3], 'the screen', STARTED_MS, (line) => line.trim() === '99');
  if (process.env.VIEW) viewer();
  // A profile last used by a container that was removed still names that container as its holder.
  for (const lock of ['SingletonLock', 'SingletonCookie', 'SingletonSocket']) rmSync(`/profile/${lock}`, { force: true });
  const flags = ['--no-sandbox', '--user-data-dir=/profile', '--password-store=basic', '--no-first-run', '--no-default-browser-check', '--start-maximized', `--window-size=${width},${height}`, `--remote-debugging-port=${PORT}`];
  const chrome = spawn(chromium(), [...flags, url], { stdio: ['ignore', 'ignore', 'pipe'] });
  const address = await said(chrome.stderr, 'the browser', STARTED_MS, (line) => line.match(/DevTools listening on (ws:\S+)/)?.[1]);
  const answers = await tools(chrome, address);
  say({ ready: true });
  for await (const line of createInterface({ input: process.stdin })) {
    const { tool, args } = JSON.parse(line);
    try {
      if (!answers[tool]) throw new Error(`no tool ${tool}`);
      say({ ok: true, result: await answers[tool](args ?? {}) });
    } catch (error) {
      say({ ok: false, error: String((error as Error).message ?? error) });
    }
    if (tool === 'quit') break;
  }
  process.exit(0);
}

await main().catch((error: Error) => {
  say({ ready: false, error: String(error.message ?? error) });
  process.exit(1);
});

// The container's browser, doubled: started on an address with a screen size, it speaks the browser's lines over a
// Figma editor held in state.json beside this file. Each control's ref is its name, so a click says what it pressed.
// A signed-out one is signed in by a tap on its page. The publish dialog holds two rows of its list at a time, and opens
// on the list of an earlier look: first alone, then with the new count beside it.
import { readFileSync, writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';

const file = new URL('./state.json', import.meta.url);
const state = JSON.parse(readFileSync(file, 'utf8'));
const [url, width, height] = process.argv.slice(2);
Object.assign(state, { url, phase: 'editor', top: 0, cached: 2, screen: `${width}x${height}`, profile: process.env.WF_DESIGN_PROFILE, browser: 'running' });

const say = (line: object) => process.stdout.write(`${JSON.stringify(line)}\n`);
const control = (role: string, name: string) => ({ role, name, ref: name });
const text = (said: string) => `- statictext "${said}"`;

const REVIEW = 'Review unpublished changes';
// Drawn anew as they are pressed: the button that opens the dialog, and, in a file with nothing unpublished, the way to
// its changes a loading editor shows at first.
const redrawn = new Set(['Publish this file', ...(state.unpublished.length ? [] : [REVIEW])]);

function page() {
  const review = state.unpublished.length || redrawn.has(REVIEW) ? [control('button', REVIEW)] : [];
  const editor = [control('button', 'Assets'), control('button', 'Edit file menu'), ...review];
  const libraries = control('button', 'Libraries');
  const at = { url: state.url };
  if (state.signedOut) return { refs: [control('link', 'Log in')], outline: text('Log in to Figma'), page: { url: 'https://www.figma.com/login?next=x' } };
  if (state.phase === 'assets') return { refs: [...editor, libraries], outline: '', page: at };
  if (state.phase === 'libraries') return { refs: [...editor, libraries, control('button', 'Publish this file')], outline: text('Publish…'), page: at };
  if (state.phase === 'menu') return { refs: [...editor, control('menuitem', 'Show version history')], outline: '', page: at };
  if (state.phase === 'history') return { refs: editor, outline: [text('Version history'), ...state.history.map(text)].join('\n'), page: at };
  if (state.phase !== 'dialog') return { refs: editor, outline: '', page: at };
  const publish = control('button', 'Publish');
  const unchanged = ['- button "Unchanged (3)"', text('Unchanged'), text('(3)')];
  const count = state.unpublished.length;
  if (state.cached) {
    state.cached -= 1;
    const counted = state.cached ? '118 of 118' : `118 of ${count}`;
    const old = [`- button "Changes (${counted})"`, text('Changes'), text(`(${counted})`), text('Components'), text('Divider'), text('Modified'), ...(state.cached ? [] : unchanged)];
    return { refs: [publish], outline: ['    - dialog "Publish library"', ...old, '- button "Cancel"'].join('\n'), page: at };
  }
  const rows = state.unpublished.slice(state.top, state.top + 2);
  const heads = state.top ? [] : [`- button "Changes (${count} of ${count})"`, text('Changes'), text(`(${count} of ${count})`)];
  const headed = ([group]: string[], at: number) => state.unpublished[state.top + at - 1]?.[0] !== group;
  const listed = count
    ? [...heads, ...rows.flatMap((row: string[], at: number) => [...(headed(row, at) ? [text(row[0])] : []), `  ${text(row[1])}`, text(row[2])]), ...unchanged]
    : unchanged;
  const outline = ['    - dialog "Publish library"', text('Publish library'), ...listed, '- button "Cancel"', text('Cancel')].join('\n');
  const refs = [control('textbox', 'Description of changes (optional)'), control('button', 'Cancel'), ...rows.map(([, name, change]: string[]) => control('checkbox', `Include ${name} in publish ${name} ${change}`)), ...(count ? [publish] : [])];
  return { refs, outline, page: at };
}

const pressed: Record<string, () => void> = {
  Assets: () => (state.phase = 'assets'),
  Libraries: () => (state.phase = 'libraries'),
  [REVIEW]: () => (state.phase = 'libraries'),
  'Publish this file': () => (state.phase = 'dialog'),
  Cancel: () => (state.phase = 'libraries'),
  Publish: () => {
    state.history.unshift(state.typed);
    state.unpublished = [];
    state.phase = 'editor';
  },
  'Edit file menu': () => (state.phase = 'menu'),
  'Show version history': () => (state.phase = 'history'),
};

const answers: Record<string, (args: { ref: string; text: string; url: string }) => object> = {
  state: page,
  click: ({ ref }) => {
    if (redrawn.delete(ref)) return { clicked: null };
    pressed[ref]();
    return { clicked: ref };
  },
  // The row brought into sight becomes the first of those held.
  reveal: ({ ref }) => {
    state.top = state.unpublished.findIndex(([, name]: string[]) => ref.startsWith(`Include ${name} in publish`));
    return { revealed: ref };
  },
  type: ({ text: typed }) => {
    state.typed = typed;
    return { typed: typed.length };
  },
  where: () => ({ urls: [state.url] }),
  goto: ({ url }) => {
    state.url = url;
    return {};
  },
  frame: () => ({ jpeg: Buffer.from(state.signedOut ? 'the sign-in page' : 'the files').toString('base64'), editable: state.signedOut }),
  tap: () => {
    state.signedOut = false;
    state.url = 'https://www.figma.com/files/recent';
    return {};
  },
  quit: () => {
    state.browser = 'quit';
    return { quit: true };
  },
};

say({ ready: true });
for await (const line of createInterface({ input: process.stdin })) {
  const { tool, args } = JSON.parse(line);
  state.calls.push(tool);
  const result = answers[tool](args);
  writeFileSync(file, JSON.stringify(state));
  say({ ok: true, result });
  if (tool === 'quit') break;
}
process.exit(0);

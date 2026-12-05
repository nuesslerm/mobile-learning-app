// Builds the keyboard for a plain HTML page (the VNC viewer) as one IIFE, `window.MockKeyboard.mount(host, onKey)`.
// `--check` fails when the committed bundle is stale.
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';

import { build } from 'vite';

const DIR = path.resolve(import.meta.dirname, '..');
const OUT = path.resolve(DIR, '../../../clis/wf-login/src/infrastructure/vnc/js/mock_keyboard.js');

const result = await build({
  root: DIR,
  logLevel: 'silent',
  configFile: false,
  esbuild: { jsx: 'automatic' },
  define: { 'process.env.NODE_ENV': '"production"' },
  build: {
    write: false,
    minify: true,
    lib: { entry: path.resolve(DIR, 'src/adapters/standalone.tsx'), formats: ['iife'], name: 'MockKeyboardBundle', fileName: () => 'mock_keyboard.js' },
  },
});
const output = (Array.isArray(result) ? result[0] : result).output[0].code;

if (process.argv.includes('--check')) {
  const fresh = readFileSync(OUT, 'utf8') === output;
  console.log(JSON.stringify({ path: path.relative(process.cwd(), OUT), bytes: output.length, fresh }));
  process.exit(fresh ? 0 : 1);
}
writeFileSync(OUT, output);
console.log(JSON.stringify({ path: path.relative(process.cwd(), OUT), bytes: output.length, written: true }));

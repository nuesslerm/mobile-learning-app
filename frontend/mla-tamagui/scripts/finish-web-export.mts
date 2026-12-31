#!/usr/bin/env node
// What follows `expo export --platform web`: refuses an export with a page the static render gave up on, and leaves out what nothing serves.
// Usage: node scripts/finish-web-export.mts <dir>
import { copyFileSync, globSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { join } from 'node:path';

/** React writes this comment where the server left a part of the page to the client. */
const GAVE_UP = '<!--$!-->';

const [dir] = process.argv.slice(2);
if (!dir) throw new Error('usage: node scripts/finish-web-export.mts <dir>');

// Expo writes a page once for every way to name its route groups: `(app)/tamil/x`, `(content)/tamil/x` and `tamil/x`. Addresses name none.
for (const group of globSync('**/(*)', { cwd: dir })) rmSync(join(dir, group), { recursive: true, force: true });

const failed = globSync('**/*.html', { cwd: dir }).filter((page) => readFileSync(join(dir, page), 'utf8').includes(GAVE_UP));
if (failed.length > 0) {
  const rejected = `${dir}.rejected`;
  rmSync(rejected, { recursive: true, force: true });
  renameSync(dir, rejected);
  process.stderr.write(`the static render failed in ${failed.length} pages (a client-rendered boundary), export moved to ${rejected}: ${failed.join(', ')}\n`);
  process.exit(1);
}
copyFileSync(join(dir, 'index.html'), join(dir, '404.html'));

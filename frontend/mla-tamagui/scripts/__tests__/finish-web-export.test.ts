import { spawnSync } from 'node:child_process';
import { globSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

const SCRIPT = join(__dirname, '../finish-web-export.mts');

describe('finish-web-export', () => {
  let home: string;
  const finish = (pages: Record<string, string>) => {
    for (const [page, html] of Object.entries(pages)) {
      mkdirSync(dirname(join(home, 'dist', page)), { recursive: true });
      writeFileSync(join(home, 'dist', page), html);
    }
    return spawnSync(process.execPath, [SCRIPT, join(home, 'dist')], { encoding: 'utf8' });
  };
  const files = () => globSync('**/*.{html,js}', { cwd: home }).sort();

  beforeEach(() => void (home = mkdtempSync(join(tmpdir(), 'web-export-'))));
  afterEach(() => rmSync(home, { recursive: true, force: true }));

  it('given pages written once per route group, when the export is finished, then one of each is left, with the home page for an unknown address', () => {
    const { status } = finish({
      'index.html': 'home', '(app)/index.html': 'home', '(app)/(content)/tamil/[id].html': 'letter', '(content)/tamil/[id].html': 'letter', 'tamil/[id].html': 'letter', '_expo/static/js/web/a.js': 'code',
    });

    expect(status).toBe(0);
    expect(files()).toEqual(['dist/404.html', 'dist/_expo/static/js/web/a.js', 'dist/index.html', 'dist/tamil/[id].html']);
    expect(readFileSync(join(home, 'dist/404.html'), 'utf8')).toBe('home');
  });

  it('given a page the static render gave up on, when the export is finished, then it fails by name and the export is set aside', () => {
    const { status, stderr } = finish({ 'index.html': 'home', 'reader.html': '<div><!--$!--></div>' });

    expect(status).toBe(1);
    expect(stderr).toContain('the static render failed in 1 pages');
    expect(stderr).toContain('reader.html');
    expect(files()).toEqual(['dist.rejected/index.html', 'dist.rejected/reader.html']);
  });
});

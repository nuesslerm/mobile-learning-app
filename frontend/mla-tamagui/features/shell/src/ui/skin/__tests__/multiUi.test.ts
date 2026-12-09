import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const read = (path: string) => readFileSync(join(__dirname, path), 'utf8');
const names = (source: string, pattern: RegExp) => [...source.matchAll(pattern)].map((m) => m[1]!);

describe('multiUi', () => {
  it('Given the @lib/skin/ui declarations, When the multi-skin build resolves it to multiUi, Then every declared name is exported', () => {
    const declared = names(read('../../../../../../../libraries/skin/src/ports/ui.ts'), /^export declare (?:const|function) (\w+)/gm);
    const source = read('../multiUi.tsx');
    const destructured = names(source, /^export const \{([^}]+)\}/gm).flatMap((list) => list.split(',').map((n) => n.trim()));
    const exported = new Set([...names(source, /^export (?:const|function) (\w+)/gm), ...destructured]);

    expect(declared.length).toBeGreaterThan(50);
    expect(declared.filter((name) => !exported.has(name))).toEqual([]);
  });
});

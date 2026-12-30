// `node tooling/build-engine/cargo-lock-slice.ts <Cargo.lock> <crate>...`, an Nx runtime input: the hash of the lock entries the crates'
// closure reaches (as `wf ship` keys images), or of the whole file when it does not parse or lacks a crate.
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { parse } from 'smol-toml';

type LockPackage = { name: string; version?: string; source?: string; checksum?: string; dependencies?: string[] };

const sha = (text: string) => createHash('sha256').update(text).digest('hex');

function closure(text: string, roots: string[]): string[] | null {
  let lock: { package?: LockPackage[] };
  try {
    lock = parse(text) as typeof lock;
  } catch {
    return null;
  }
  const byName = new Map<string, LockPackage[]>();
  for (const p of Array.isArray(lock.package) ? lock.package : []) {
    byName.set(p.name, [...(byName.get(p.name) ?? []), p]);
  }
  // a dependency is written `name`, `name version` or `name version (source)`
  const find = (spec: string) => {
    const [name, version, source] = String(spec).split(' ');
    return (byName.get(name) ?? []).find(
      (p) => (!version || p.version === version) && (!source || `(${p.source})` === source)
    );
  };
  const start = roots.map((r) => (byName.get(r) ?? []).find((p) => !p.source));
  if (start.some((p) => !p)) return null;
  const seen = new Map<string, LockPackage>();
  for (const stack = start as LockPackage[]; stack.length; ) {
    const p = stack.pop() as LockPackage;
    const key = [p.name, p.version, p.source ?? '', p.checksum ?? ''].join(' ');
    if (seen.has(key)) continue;
    seen.set(key, p);
    stack.push(...(p.dependencies ?? []).map(find).filter((d): d is LockPackage => Boolean(d)));
  }
  return [...seen.keys()].sort();
}

const [lockfile, ...roots] = process.argv.slice(2);
if (!lockfile || !existsSync(lockfile)) {
  process.stdout.write('no lockfile\n');
} else {
  const text = readFileSync(lockfile, 'utf8');
  const entries = closure(text, roots);
  process.stdout.write(entries ? `slice ${sha(entries.join('\n'))}\n` : `whole ${sha(text)}\n`);
}

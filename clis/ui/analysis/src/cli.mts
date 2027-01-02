import { readFileSync } from 'node:fs';
import path from 'node:path';
import { loadCompiler, scenarioSources, sourceProgram } from './adapters/compiler.mts';
import { plan } from './core/contracts.mts';
import { buildMap } from './core/map.mts';
import type { InteractionMap } from './core/map.mts';
import { readClaims } from './core/scenarios.mts';
import { listScreens } from './core/screens.mts';
import type { Exclusion } from './core/screens.mts';

try {
  const [verb, root, appPath = 'frontend/mla-tamagui'] = process.argv.slice(2);
  if (verb === 'map' && root) {
    const workspace = path.resolve(root);
    const app = path.resolve(workspace, appPath);
    const ts = loadCompiler(app);
    process.stdout.write(JSON.stringify(buildMap(ts, workspace, app, sourceProgram(ts, app))) + '\n');
  } else if (verb === 'screens' && root) {
    const app = path.resolve(root, appPath);
    const { mapping, excluded, states } = JSON.parse(readFileSync(0, 'utf8')) as { mapping: InteractionMap; excluded: Exclusion[]; states?: number };
    process.stdout.write(JSON.stringify(listScreens(mapping, excluded, readClaims(loadCompiler(app), scenarioSources(app)), states)) + '\n');
  } else if (verb === 'contracts') {
    const mapping = JSON.parse(readFileSync(0, 'utf8')) as InteractionMap;
    process.stdout.write(JSON.stringify(plan(mapping)) + '\n');
  } else {
    throw new Error('Expected map <workspace> [app], or screens <workspace> [app] or contracts with a document on stdin');
  }
} catch (error) {
  process.stderr.write((error instanceof Error ? error.message : String(error)) + '\n');
  process.exitCode = 1;
}

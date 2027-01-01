import { globSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import type { ScenarioSource } from '../core/scenarios.mts';
import type { Compiler } from '../core/source.mts';

export function loadCompiler(app: string): Compiler {
  return createRequire(path.join(app, 'package.json'))('typescript') as Compiler;
}

/** Each feature's scenarios, in its `testing/` ring. */
export function scenarioSources(app: string): ScenarioSource[] {
  return globSync(['features/*/testing/scenarios.ts', 'features/*/src/testing/scenarios.ts'], { cwd: app }).sort()
    .map(file => ({ feature: file.split(path.sep)[1], path: file, text: readFileSync(path.join(app, file), 'utf8') }));
}

export function sourceProgram(ts: Compiler, app: string) {
  const config = ts.readConfigFile(path.join(app, 'tsconfig.json'), ts.sys.readFile);
  if (config.error) throw new Error(ts.flattenDiagnosticMessageText(config.error.messageText, '\n'));
  const parsed = ts.parseJsonConfigFileContent(config.config, ts.sys, app);
  const router = path.join(app, 'app');
  const sourceFiles = ts.sys.readDirectory(router, ['.ts', '.tsx']).sort();
  const files = sourceFiles.filter(file => !/^[_+]/.test(path.basename(file)) && !file.endsWith('.d.ts'));
  const layouts = sourceFiles.filter(file => /^_layout\.tsx?$/.test(path.basename(file)));
  if (!files.length) throw new Error(`No Expo routes found under ${router}`);
  const registry = path.join(app, 'features/shell/src/ui/AppDrawerContent.tsx');
  const program = ts.createProgram([...files, ...layouts, ...(ts.sys.fileExists(registry) ? [registry] : [])], parsed.options);
  return { program, files, layouts, registry, router };
}

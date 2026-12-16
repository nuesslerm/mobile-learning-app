import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { expect, it } from 'vitest';

type Target = { inputs?: (string | object)[]; metadata?: { tags?: string[] } };
type Project = { targets: Record<string, Target>; namedInputs: Record<string, string[]> };

const features = fileURLToPath(new URL('../../features/', import.meta.url));
const project = JSON.parse(readFileSync(join(features, 'leetcode/project.json'), 'utf8')) as Project;

// A `{projectRoot}/<dir>/**/*` input reads the files under that directory (all this feature's ring inputs have that shape).
const dir = (input: string) => input.replace(/^!?\{projectRoot\}\//, '').replace(/\*\*\/\*$/, '');
const reads = (inputs: (string | object)[] = [], file: string) =>
  inputs.some((input) => typeof input === 'string' && input.startsWith('{projectRoot}/') && file.startsWith(dir(input)));
const outerRingsRead = (file: string) => !project.namedInputs.outerRings.some((input) => input.startsWith('!') && file.startsWith(dir(input)));
const flowTargets = Object.entries(project.targets).filter(([name]) => name.startsWith('test:flow:'));

it('does not rerun a flow test or an e2e test when only an inner ring of the feature changes', () => {
  // Given the leetcode feature's flow targets and the named input its e2e targets read
  // When a file in each inner ring changes
  for (const file of ['domain/editor/caretDrag.ts', 'data/runner/judge.ts', 'state/drafts.ts', 'plan/state/useRealize.ts']) {
    // Then no flow target reads it and the e2e input leaves it out
    expect(flowTargets.filter(([, target]) => reads(target.inputs, file)).map(([name]) => name), file).toEqual([]);
    expect(outerRingsRead(file), file).toBe(false);
  }
});

it('reruns the ui flow target, and the e2e input, when a ui file changes', () => {
  // Given the same targets
  // When a ui file and a plan sub-feature ui file change
  // Then the ring's own flow target and the e2e input read it, and the other ring's flow target does not
  expect(reads(project.targets['test:flow:ui'].inputs, 'ui/ProblemEditor.tsx')).toBe(true);
  expect(reads(project.targets['test:flow:plan-ui'].inputs, 'plan/ui/PlanScreen.tsx')).toBe(true);
  expect(reads(project.targets['test:flow:plan-ui'].inputs, 'ui/ProblemEditor.tsx')).toBe(false);
  expect(outerRingsRead('ui/ProblemEditor.tsx')).toBe(true);
});

it('makes the di unit target read the data and state it wires', () => {
  // Given the di unit target
  const inputs = project.targets['test:unit:di'].inputs;
  // When the files of the rings di imports change
  // Then it reads each of them, and not ui, which di never imports
  for (const file of ['data/x.ts', 'state/x.ts', 'domain/x.ts', 'di/x.ts']) expect(reads(inputs, file), file).toBe(true);
  expect(reads(inputs, 'ui/x.tsx')).toBe(false);
});

it('tags every ring-scoped target with its ring and flow targets with the flow lane', () => {
  // Given the ring-scoped targets
  const scoped = Object.entries(project.targets).filter(([name]) => /^(lint|test:unit|test:flow):(domain|data|state|ui|di|routes|testing|plan-)/.test(name));
  // When their tags are read
  // Then each carries a ring tag, and a flow target the flow lane tags too
  expect(scoped.length).toBeGreaterThan(0);
  for (const [name, target] of scoped) {
    expect(target.metadata?.tags?.some((tag) => tag.startsWith('ring:')), name).toBe(true);
    if (name.startsWith('test:flow:')) expect(target.metadata?.tags, name).toEqual(expect.arrayContaining(['on:node', 'run:flow']));
  }
});

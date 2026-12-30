import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { expect, it } from 'vitest';

import { createNodes } from '../../../../tooling/build-engine/feature-flow';

type Target = { inputs?: (string | object)[]; metadata?: { suite?: string; tags?: string[] } };
type Project = { targets: Record<string, Target>; namedInputs: Record<string, string[]> };

const features = fileURLToPath(new URL('../../features/', import.meta.url));
const project = JSON.parse(readFileSync(join(features, 'leetcode/project.json'), 'utf8')) as Project;

// A `{projectRoot}/<dir>/**/*` input reads the files under that directory (all this feature's ring inputs have that shape).
const dir = (input: string) => input.replace(/^!?\{projectRoot\}\//, '').replace(/\*\*\/\*$/, '');
const reads = (inputs: (string | object)[] = [], file: string) =>
  inputs.some((input) => typeof input === 'string' && input.startsWith('{projectRoot}/') && file.startsWith(dir(input)));
const outerRingsRead = (file: string) => !project.namedInputs.outerRings.some((input) => input.startsWith('!') && file.startsWith(dir(input)));
const featureRoot = 'frontend/mla-tamagui/features/leetcode';
const flowFiles = readdirSync(join(features, 'leetcode'), { recursive: true, encoding: 'utf8' })
  .filter((file) => /\.flow\.test\.tsx?$/.test(file))
  .map((file) => `${featureRoot}/${file}`);
const [[, inferred]] = await createNodes[1](
  [`${featureRoot}/project.json`, ...flowFiles],
  undefined,
  { workspaceRoot: fileURLToPath(new URL('../../../../', import.meta.url)), nxJsonConfiguration: {} },
);
const flowTargets = Object.entries(inferred.projects?.[featureRoot].targets as Record<string, Target>);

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
  expect(flowTargets.filter(([, target]) => reads(target.inputs, 'ui/ProblemEditor.tsx')).map(([name]) => name)).toContain('test:flow:ui:editor');
  expect(flowTargets.filter(([, target]) => reads(target.inputs, 'plan/ui/PlanScreen.tsx')).map(([name]) => name)).toEqual(['test:flow:ui:plan:state']);
  expect(flowTargets.filter(([, target]) => reads(target.inputs, 'ui/ProblemEditor.tsx')).map(([name]) => name)).not.toContain('test:flow:ui:plan:state');
  expect(outerRingsRead('ui/ProblemEditor.tsx')).toBe(true);
});

it('tags every flow target with its ring, suite, package and language', () => {
  // Given the feature's flow targets
  // When their tags are read
  // Then each says where it belongs
  for (const [name, target] of flowTargets) {
    expect(target.metadata?.suite, name).toBe('flow');
    expect(target.metadata?.tags, name).toEqual(expect.arrayContaining([expect.stringMatching(/^ring:/), 'package:feature-leetcode', 'language:typescript']));
  }
});

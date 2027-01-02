import type { TestProject } from 'vitest/node';

import { loadGraph } from '../adapters/engine.ts';
import type { Graph } from '../core/graph.ts';
import { createSample, REPO } from './fixtures/sample.ts';

declare module 'vitest' {
  export interface ProvidedContext {
    repository: Graph;
    sample: Graph;
  }
}

/** Loads each graph once for the whole run: every question about it is then a lookup. */
export default async function setup({ provide }: TestProject) {
  const workspace = createSample();
  try {
    const [repository, sample] = await Promise.all([loadGraph(REPO), loadGraph(workspace.root)]);
    provide('repository', repository);
    provide('sample', sample);
  } finally {
    workspace.remove();
  }
}

import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { inject } from 'vitest';

import { fileReaders } from '../core/graph.ts';
import { REPO } from './fixtures/sample.ts';

/** The repository's targets that read the file. A file that moved fails the case that names it: nothing reads a path that is gone. */
export function readersInRepository(file: string): string[] {
  if (!existsSync(join(REPO, file))) throw new Error(`${file} does not exist: name the file that replaced it`);
  return fileReaders(inject('repository'), file);
}

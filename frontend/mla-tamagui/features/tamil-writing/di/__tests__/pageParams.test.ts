import { describe, expect, it } from 'vitest';

import { tamilPageParams } from '../pageParams';

describe('Tamil page params', () => {
  it('given the subjects of the tracks and the handwriting characters, when listed, then no subject id repeats', () => {
    const subjects = tamilPageParams.subjects().map((p) => p.subjectId);

    expect(subjects.length).toBeGreaterThan(0);
    expect(new Set(subjects).size).toBe(subjects.length);
  });
});

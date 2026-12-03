import { describe, expect, it } from 'vitest';

import { tamilPageParams } from '../pageParams';

describe('Tamil page params', () => {
  it('given the course, when the web export asks for lessons and tracks, then each id is listed once as its route param', () => {
    const lessons = tamilPageParams.lessons().map((p) => p.lessonId);
    const tracks = tamilPageParams.tracks().map((p) => p.trackId);

    expect([lessons.length > 0, new Set(lessons).size === lessons.length]).toEqual([true, true]);
    expect([tracks.length > 0, new Set(tracks).size === tracks.length]).toEqual([true, true]);
  });

  it('given the subjects of the tracks and the handwriting characters, when listed, then no subject id repeats', () => {
    const subjects = tamilPageParams.subjects().map((p) => p.subjectId);

    expect(subjects.length).toBeGreaterThan(0);
    expect(new Set(subjects).size).toBe(subjects.length);
  });
});

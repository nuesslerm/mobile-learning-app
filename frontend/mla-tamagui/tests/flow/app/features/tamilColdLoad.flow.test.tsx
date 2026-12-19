import { hydrationErrors, screen, waitFor } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import * as writeRoute from '../../../../app/(app)/(content)/tamil/write/[subjectId]';
import { TamilCourse } from '../../../../features/tamil-writing/domain/course';
import { TRACKS } from '../../../../features/tamil-writing/domain/tracks';

import { app } from '../../app';

type Listed = { generateStaticParams?: () => Record<string, string | string[]>[] };

function listedIds(route: Listed, key: string): string[] {
  return (route.generateStaticParams?.() ?? []).map((params) => String(params[key])).sort();
}

describe('Tamil routes opened cold from the web export', () => {
  it('given the write route, when the export lists its pages, then every letter and word has its own', () => {
    const subjects = [...new Set([...TamilCourse.getAllCharacterIds(), ...TRACKS.flatMap((track) => track.subjects.map((subject) => subject.id))])].sort();
    expect(listedIds(writeRoute, 'subjectId')).toEqual(subjects);
  });

  it.each(['uyir-a', 'word-uyir-a'])(
    'given a cold load of /tamil/write/%s, when the browser hydrates the prerendered page, then React reports nothing and the pad shows',
    async (subjectId) => {
      const caught = hydrationErrors();
      await app.render(`/tamil/write/${subjectId}`, { prerender: 'export' });
      await waitFor(() => expect(screen.getByTestId('TamilWriteScreen')).toBeTruthy());
      caught.stop();
      expect(caught.seen).toEqual([]);
    }
  );

  it('given a cold link to the last letter of a lesson, when the pad hydrates, then the writing session stays within the lesson', async () => {
    const caught = hydrationErrors();
    await app.render('/tamil/write/uyir-uu', { prerender: 'export', search: { lessonId: 'uyir-1' } });
    await waitFor(() => expect(screen.getByLabelText('Next character').getAttribute('aria-disabled')).toBe('true'));
    caught.stop();
    expect(caught.seen).toEqual([]);
  });

  it('given a cold load of /tamil/write/no-such-subject, an id the export has no page for, when the browser hydrates the template page, then React reports nothing and the screen says it is missing', async () => {
    const caught = hydrationErrors();
    await app.render('/tamil/write/no-such-subject', { prerender: 'export' });
    await waitFor(() => expect(screen.getByTestId('TamilWriteMissing')).toBeTruthy());
    caught.stop();
    expect(caught.seen).toEqual([]);
  });
});

import {
  act,
  fireEvent,
  routerHarness,
  screen,
  userEvent,
  waitFor,
} from '@lib/flow-test-harness';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { app } from '../../../../tests/flow/app';
import { useTamilProgressStore } from '../../state/tamilProgressStore';

describe('Tamil writing course flow', () => {
  beforeEach(() => {
    useTamilProgressStore.setState({ characters: {}, totalAttempts: 0 });
  });

  it('given the course catalogue, when the list renders, then every lesson gets a row with its Tamil title', async () => {
    await app.render('/tamil/alphabet');

    await waitFor(() => {
      expect(screen.getByTestId('TamilCourseScreen')).toBeTruthy();
    });

    // Six base lessons plus one per consonant: the whole உயிர்மெய் grid.
    const rows = screen.getAllByTestId('TamilLessonRow');
    expect(rows).toHaveLength(24);

    const sections = screen.getAllByTestId('TamilCourseSectionTitle');
    expect(sections.map((section) => section.textContent)).toEqual([
      'உயிர் · Vowels',
      'மெய் · Consonants',
      'ஆய்தம் · Other letters',
      'உயிர்மெய் · Combinations',
    ]);

    const firstTitle = screen.getAllByTestId('TamilLessonRowTitle')[0];
    expect(firstTitle.textContent).toContain('உயிர் எழுத்து');
  });

  it('given a lesson row, when tapped, then the full-size pad opens with the lesson’s first letter', async () => {
    await app.render('/tamil/alphabet');
    const rows = await screen.findAllByTestId('TamilLessonRow');

    await userEvent.click(rows[0]);

    expect(routerHarness().calls()).toContainEqual([
      'push',
      { pathname: '/tamil/write/[subjectId]', params: { subjectId: 'uyir-a', lessonId: 'uyir-1' } },
    ]);
  });

  it('given an existing vowel lesson link, when opened, then it shows the full-size pad for its first letter', async () => {
    await app.render('/tamil/uyir-1');

    const glyph = await screen.findByTestId('TamilWriteCanvasGuideGlyph');
    expect(glyph.textContent).toBe('அ');
    expect(getComputedStyle(glyph).fontFamily).toContain('NotoSansTamil');
  });

  it('given a lesson pad with ink, when the learner finishes and advances, then the correct letter earns progress and the next letter stays in the lesson', async () => {
    const session = await app.render('/tamil/write/uyir-a', { search: { lessonId: 'uyir-1' } });
    await session.layout('TamilWriteCanvas', { width: 320, height: 420 });
    await session.layout('TamilWriteCanvasSurface', { width: 320, height: 420 });
    await session.stroke('TamilWriteCanvasSurface', [{ x: 0.2, y: 0.25 }, { x: 0.7, y: 0.7 }]);

    await userEvent.click(screen.getByTestId('TamilWriteDone'));
    expect((await screen.findByTestId('TamilWriteVerdict')).textContent).toBe('Practice complete');
    expect(useTamilProgressStore.getState().masteryOf('uyir-a')).toBe(1);
    expect(useTamilProgressStore.getState().masteryOf('uyir-aa')).toBe(0);

    await userEvent.click(screen.getByLabelText('Next character'));
    expect(routerHarness().calls()).toContainEqual([
      'replace',
      { pathname: '/tamil/write/[subjectId]', params: { subjectId: 'uyir-aa', lessonId: 'uyir-1' } },
    ]);

    await app.render('/tamil/alphabet');
    expect((await screen.findAllByTestId('TamilLessonRowBadge'))[0].textContent).toBe('IN PROGRESS');
  });

  it('given the last letter of an alphabet lesson, when its pad opens, then next cannot leave the lesson', async () => {
    await app.render('/tamil/write/uyir-uu', { search: { lessonId: 'uyir-1' } });

    const next = await screen.findByLabelText('Next character');
    expect(next.getAttribute('aria-disabled')).toBe('true');
  });

  it('given a lesson pad, when a deep link changes the lesson, then the new lesson opens on its first letter', async () => {
    await app.render('/tamil/uyir-1');
    expect((await screen.findByTestId('TamilWriteCanvasGuideGlyph')).textContent).toBe('அ');

    act(() => {
      routerHarness().setParams({ lessonId: 'uyirmei-k' });
    });

    await waitFor(() => expect(screen.getByTestId('TamilWriteCanvasGuideGlyph').textContent).toBe('க'));
  });

  it('given an unknown lesson id, when the practice screen renders, then it says so instead of crashing', async () => {
    await app.render('/tamil/no-such-lesson');

    await waitFor(() => {
      expect(screen.getByTestId('TamilLessonMissing')).toBeTruthy();
    });
  });

  it('given the review deck, when a card is answered, then the piles move and the next card shows', async () => {
    await app.render('/tamil/review', { search: { lessonId: 'uyir-1' } });

    await waitFor(() => {
      expect(screen.getByTestId('TamilReviewScreen')).toBeTruthy();
    });

    // The prompt is what the letter is called, never the letter itself.
    const prompt = screen.getByTestId('TamilReviewPrompt').textContent;
    expect(prompt).toBeTruthy();
    expect(screen.queryByTestId('TamilReviewCanvasGuideGlyph')).toBeNull();
    expect(screen.getByTestId('TamilReviewKnownCount').textContent).toContain('0 GOT IT');

    await userEvent.click(screen.getByTestId('TamilReviewGotIt'));

    await waitFor(() => {
      expect(screen.getByTestId('TamilReviewKnownCount').textContent).toContain('1 GOT IT');
    });
    expect(screen.getByTestId('TamilReviewPrompt').textContent).not.toBe(prompt);
    expect(useTamilProgressStore.getState().totalAttempts).toBe(1);
  });

  it('given a card the learner cannot write, when the letter is revealed, then it is shown with its name', async () => {
    await app.render('/tamil/review', { search: { lessonId: 'uyir-1' } });

    await waitFor(() => {
      expect(screen.getByTestId('TamilReviewScreen')).toBeTruthy();
    });

    await userEvent.click(screen.getByTestId('TamilReviewReveal'));

    await waitFor(() => {
      expect(screen.getByTestId('TamilReviewAnswerGlyph')).toBeTruthy();
    });
    expect(screen.getByTestId('TamilReviewAnswerName').textContent).toBeTruthy();
    expect(screen.getByTestId('TamilReviewCanvasGuideGlyph').textContent).toBe(screen.getByTestId('TamilReviewAnswerGlyph').textContent);

    // Missing it puts it in the other pile, and the answer hides again.
    await userEvent.click(screen.getByTestId('TamilReviewAgain'));
    await waitFor(() => {
      expect(screen.getByTestId('TamilReviewLearningCount').textContent).toContain('1 AGAIN');
    });
    expect(screen.queryByTestId('TamilReviewCanvasGuideGlyph')).toBeNull();
  });

  it('Given a guided character, When its pad opens, Then it shows a clean glyph and lets the learner opt into guidance', async () => {
    await app.render('/tamil/write/uyir-a');

    await waitFor(() => screen.getByTestId('TamilWriteCanvasGuideGlyph'));
    expect(screen.queryByText('Check strokes')).toBeNull();
    expect(screen.getByTestId('TamilWriteDone').getAttribute('aria-disabled')).toBe('true');

    await userEvent.click(screen.getByLabelText('Toggle stroke guide'));
    await waitFor(() => screen.getByText('Check strokes'));
  });

  it('Given a word to write, When its pad renders, Then it shows the bundled-font model', async () => {
    await app.render('/tamil/write/word-uyir-i');

    const glyph = await waitFor(() => screen.getByTestId('TamilWriteCanvasGuideGlyph'));
    expect(glyph.textContent).toBe('இலை');
    expect(getComputedStyle(glyph).fontFamily).toContain('NotoSansTamil');
  });

  it('Given a pure consonant pad with ink, When the learner self-checks, Then local mastery records the attempt once', async () => {
    await app.render('/tamil/write/mei-m');
    const surface = await waitFor(() => screen.getByTestId('TamilWriteCanvasSurface'));
    fireEvent.pointerDown(surface, { clientX: 10, clientY: 10, pointerId: 1 });
    fireEvent.pointerMove(surface, { clientX: 40, clientY: 40, pointerId: 1 });
    fireEvent.pointerUp(surface, { clientX: 40, clientY: 40, pointerId: 1 });
    await waitFor(() => expect(screen.getByTestId('TamilWriteHint').textContent).toBe('1 stroke'));

    await userEvent.click(screen.getByTestId('TamilWriteDone'));
    await waitFor(() => expect(screen.getByTestId('TamilWriteVerdict').textContent).toBe('Practice complete'));
    expect(useTamilProgressStore.getState().characters['mei-m']?.attempts).toBe(1);
  });

  it('given ink on one write pad, when a link opens another subject on the same screen, then its pad starts empty', async () => {
    await app.render('/tamil/write/uyir-a');
    await waitFor(() => {
      expect(screen.getByTestId('TamilWriteCanvasSurface')).toBeTruthy();
    });
    const surface = screen.getByTestId('TamilWriteCanvasSurface');
    fireEvent.pointerDown(surface, { clientX: 10, clientY: 10, pointerId: 1 });
    fireEvent.pointerMove(surface, { clientX: 40, clientY: 40, pointerId: 1 });
    fireEvent.pointerUp(surface, { clientX: 40, clientY: 40, pointerId: 1 });
    await waitFor(() => {
      expect(screen.getByTestId('TamilWriteHint').textContent).toBe('1 stroke');
    });

    // expo-router follows a link to the same route with new params by updating the mounted screen
    act(() => {
      routerHarness().setParams({ subjectId: 'word-uyir-a' });
    });

    await waitFor(() => {
      expect(screen.getByTestId('TamilWriteHint').textContent).toBe('Write it as large as you like.');
    });
  });

  it('given the write pad, when a stroke is drawn and released, then React reports no update of the screen while the pad renders', async () => {
    // oxlint-disable-next-line no-restricted-properties -- spy on console to assert React logs no update warning, not a project module
    const errors = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    await app.render('/tamil/write/uyir-a');
    await waitFor(() => {
      expect(screen.getByTestId('TamilWriteCanvasSurface')).toBeTruthy();
    });

    const surface = screen.getByTestId('TamilWriteCanvasSurface');
    fireEvent.pointerDown(surface, { clientX: 10, clientY: 10, pointerId: 1 });
    fireEvent.pointerMove(surface, { clientX: 40, clientY: 40, pointerId: 1 });
    fireEvent.pointerUp(surface, { clientX: 40, clientY: 40, pointerId: 1 });

    await waitFor(() => {
      expect(screen.getByTestId('TamilWriteDone')).toBeTruthy();
    });
    const reported = errors.mock.calls.map((call) => String(call[0]));
    errors.mockRestore();
    expect(reported.filter((m) => m.includes('Cannot update a component'))).toEqual([]);
  });
});
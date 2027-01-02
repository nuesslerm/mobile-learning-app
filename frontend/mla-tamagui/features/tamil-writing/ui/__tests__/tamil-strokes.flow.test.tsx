import { act, fireEvent, screen, userEvent, waitFor, type FlowSession, type StrokeTransform } from '@lib/flow-test-harness';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { app } from '../../../../tests/flow/app';

const surfaceId = 'TamilWriteCanvasSurface';
const padSize = { width: 320, height: 420 };

async function guidedPad() {
  const session = await app.render('/tamil/write/uyir-a');
  await session.layout('TamilWriteCanvas', padSize);
  await session.layout(surfaceId, padSize);
  await userEvent.click(screen.getByLabelText('Toggle stroke guide'));
  return session;
}

async function traceGuide(session: FlowSession, count: number, transform?: StrokeTransform) {
  const surface = session.getByTestId(surfaceId);
  const path = surface.getAttribute('data-active-guide') ?? '';
  const points = path.split(/(?=[MQL])/)
    .map((command) => command.trim().split(/\s+/).slice(-2).map(Number))
    .filter(([x, y]) => Number.isFinite(x) && Number.isFinite(y))
    .map(([x, y]) => ({ x: x / padSize.width, y: y / padSize.height }));
  expect(points.length).toBeGreaterThan(1);
  await session.stroke(surfaceId, points, { samplesPerSegment: 8, transform });
  await waitFor(() => expect(surface.getAttribute('data-ink-count')).toBe(String(count)));
}

describe('Tamil writing stroke guide', () => {
  it('given the full-size pad’s guide, when both reference strokes are drawn, then the check accepts the writing', async () => {
    const session = await guidedPad();

    await traceGuide(session, 1);
    await traceGuide(session, 2);
    await userEvent.click(screen.getByText('Check strokes'));

    expect((await screen.findByTestId('TamilWriteVerdict')).textContent).toBe('Your strokes followed the guide.');
  });

  it('given a letter with a guide, when one stroke is drawn, then the canvas says the second is next', async () => {
    const session = await guidedPad();
    expect(screen.getByTestId('TamilStrokeProgress').textContent).toContain('Stroke 1 of 2');

    await traceGuide(session, 1);

    expect(screen.getByTestId('TamilStrokeProgress').textContent).toContain('Stroke 2 of 2');
  });

  it.each([
    ['backwards', { reverse: true }, 'wrong way'],
    ['off the start dot', { offset: { x: -0.3, y: 0.1 } }, 'marked dot'],
    ['too short', { truncate: 0.25 }, 'Too short'],
  ] satisfies [string, StrokeTransform, string][])(
    'given the full-size pad’s guide, when the first stroke is drawn %s, then the check explains what to correct',
    async (_label, transform, expected) => {
      const session = await guidedPad();

      await traceGuide(session, 1, transform);
      await traceGuide(session, 2);
      await userEvent.click(screen.getByText('Check strokes'));

      expect((await screen.findByTestId('TamilWriteVerdict')).textContent).toContain(expected);
    }
  );
});

// The demo steps on its own clock; the test moves that clock, so each stroke is observed by itself, never raced.
const STEP_MS = 650;
const nextStroke = () => act(async () => { vi.advanceTimersByTime(STEP_MS); });

describe('Tamil writing stroke demo', () => {
  afterEach(() => vi.useRealTimers());

  it('given a letter of two strokes, when the demo plays, then each stroke is shown in turn and the demo ends by itself', async () => {
    const session = await app.render('/tamil/write/uyir-a');
    await session.layout('TamilWriteCanvas', padSize);
    await session.layout(surfaceId, padSize);
    const surface = session.getByTestId(surfaceId);
    expect(surface.getAttribute('data-active-guide')).toBe('');
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });

    fireEvent.click(screen.getByLabelText('Play stroke demo'));
    const first = surface.getAttribute('data-active-guide');
    expect(first).not.toBe('');
    await nextStroke();
    expect(surface.getAttribute('data-active-guide')).not.toBe(first);
    expect(surface.getAttribute('data-active-guide')).not.toBe('');
    expect(screen.getByLabelText('Stop demo')).toBeTruthy();

    await nextStroke();
    expect(screen.getByLabelText('Play stroke demo')).toBeTruthy();
    expect(surface.getAttribute('data-active-guide')).toBe('');
  });

  it('given a running demo, when the learner stops it, then no stroke is shown and none follows', async () => {
    const session = await app.render('/tamil/write/uyir-a');
    await session.layout('TamilWriteCanvas', padSize);
    await session.layout(surfaceId, padSize);
    await userEvent.click(screen.getByLabelText('Play stroke demo'));

    await userEvent.click(screen.getByLabelText('Stop demo'));

    expect(session.getByTestId(surfaceId).getAttribute('data-active-guide')).toBe('');
    expect(screen.getByLabelText('Play stroke demo')).toBeTruthy();
  });
});

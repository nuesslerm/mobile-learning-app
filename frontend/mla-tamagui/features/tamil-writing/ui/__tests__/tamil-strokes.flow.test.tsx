import { screen, userEvent, waitFor, type FlowSession, type StrokeTransform } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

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

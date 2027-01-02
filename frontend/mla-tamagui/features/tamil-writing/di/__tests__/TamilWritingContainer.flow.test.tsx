import { createFlowApp, screen } from '@lib/flow-test-harness';
import { describe, expect, it, vi } from 'vitest';

import { useTamilWriting } from '../../state/useCases';
import { TAMIL_WRITING_OVERRIDES, TamilWritingContainer } from '../TamilWritingContainer';

function Probe() {
  const run = useTamilWriting();
  return <button onClick={() => run({ kind: 'StopRecording' })}>stop</button>;
}

const app = createFlowApp({
  routes: { '../routes/index.tsx': { default: () => <TamilWritingContainer><Probe /></TamilWritingContainer> } },
  routesRoot: '../routes/',
  basePath: '/tamil-writing',
});

describe('the Tamil writing container', () => {
  it('given an overriding audio port, when a screen under the container stops the recording, then the override is asked', async () => {
    // Given a silent audio port
    const audio = { play: async () => {}, stop: vi.fn() };
    await app.render('/tamil-writing', { overrides: { [TAMIL_WRITING_OVERRIDES.name]: { audio } } });

    // When a screen stops the recording
    screen.getByText('stop').click();

    // Then the override is asked, once
    expect(audio.stop).toHaveBeenCalledTimes(1);
  });
});

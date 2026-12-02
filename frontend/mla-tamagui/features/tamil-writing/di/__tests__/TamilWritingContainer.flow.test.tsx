import { createFlowApp, screen } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import type { TamilWritingPorts } from '../../domain/ports';
import { useTamilWritingPorts } from '../../state/ports';
import { TAMIL_WRITING_OVERRIDES, TamilWritingContainer } from '../TamilWritingContainer';

function Probe() {
  const { audio } = useTamilWritingPorts();
  return <>{(audio as unknown as { name: string }).name}</>;
}

const app = createFlowApp({
  routes: { '../routes/index.tsx': { default: () => <TamilWritingContainer><Probe /></TamilWritingContainer> } },
  routesRoot: '../routes/',
  basePath: '/tamil-writing',
});

describe('the Tamil writing container', () => {
  it('given an overriding audio port, when a screen under the container reads its ports, then it is handed the override', async () => {
    const audio = { name: 'silent-audio' } as unknown as TamilWritingPorts['audio'];

    await app.render('/tamil-writing', { overrides: { [TAMIL_WRITING_OVERRIDES.name]: { audio } } });

    expect(screen.getByText('silent-audio')).toBeTruthy();
  });
});

import { SkinHarness } from '../../testing/SkinHarness';
import { act, createFlowApp, waitFor } from '@lib/flow-test-harness';
import { focusManager } from '@tanstack/react-query';
import { describe, expect, it, vi } from 'vitest';
import {
  CodingAgentContainer,
  CODING_AGENT_OVERRIDES,
} from '../../di/CodingAgentContainer';
import { createFixturePorts } from '../../testing/fixturePorts';
import { T3PairingScreen } from '../T3PairingScreen';

describe('Pairing screen', () => {
  it('Given the camera was denied, when the user comes back to the app, then the permission is read again', async () => {
    const get = vi.fn(async () => ({ granted: false, canAskAgain: false }));
    const ports = createFixturePorts();
    const app = createFlowApp({
      basePath: '/coding-agent',
      wrapper: SkinHarness,
      routesRoot: '../routes/',
      routes: {
        '../routes/index.tsx': {
          default: () => (
            <CodingAgentContainer>
              <T3PairingScreen onBack={() => undefined} onPair={async () => undefined} />
            </CodingAgentContainer>
          ),
        },
      },
    });
    await app.render('/coding-agent', {
      overrides: { [CODING_AGENT_OVERRIDES.name]: { ...ports, pairingCamera: { ...ports.pairingCamera, get } } },
    });
    await waitFor(() => expect(get).toHaveBeenCalledTimes(1));

    act(() => focusManager.setFocused(false));
    act(() => focusManager.setFocused(true));

    await waitFor(() => expect(get).toHaveBeenCalledTimes(2));
    focusManager.setFocused(undefined);
  });
});

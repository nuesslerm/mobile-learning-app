import { createFixturePorts } from '@feature/coding-agent/testing';
import {
  routerHarness,
  screen,
  setStackHeadersRendered,
  userEvent,
  waitFor,
} from '@lib/flow-test-harness';
import { Platform } from 'react-native';
import { afterEach, describe, expect, it } from 'vitest';

import { app } from '../../__tests__/flowApp';

const realOS = Platform.OS;

afterEach(() => {
  (Platform as { OS: string }).OS = realOS;
});

function render(route: string) {
  (Platform as { OS: string }).OS = 'ios';
  setStackHeadersRendered(true);
  return app.render(route, {
    overrides: { 'coding-agent': createFixturePorts() },
    search: { transport: 'fixture' },
  });
}

// The Tamagui skin hands a run's bar to the platform's glass header and draws none in the screen; the Orca skin always draws its own.
const ORCA = process.env.FLOW_SKIN === 'orca';
const BACK = ORCA ? 'DispatchRunHeader-Back' : 'NativeHeaderItem-Go back';

describe('Coding agent on the native header', () => {
  it("Given a dispatch run, When its bar's back item is pressed, Then the router went back", async () => {
    // Given the run screen
    await render('/coding-agent/runs/fx-run-finished');
    await waitFor(() => screen.getByTestId(BACK));
    if (!ORCA) expect(screen.queryByTestId('DispatchRunHeader')).toBeNull();

    // When the back item is pressed
    await userEvent.click(screen.getByTestId(BACK));

    // Then the router went back
    expect(routerHarness().calls()).toContainEqual(['back']);
  });
});

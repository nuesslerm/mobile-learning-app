import { createFixturePorts } from '@feature/coding-agent/testing';
import { act, screen, waitFor } from '@lib/flow-test-harness';
import { afterEach, describe, expect, it } from 'vitest';

import { app } from '../../__tests__/flowApp';

const KEYBOARD_HEIGHT = 300;
const FX_THREAD_BASIC = 'fx-thread-fx-basic';

// the keyboard up, signalled the way the device harness does it
function setKeyboard(height: number) {
  Object.assign(window, { __MCP_KEYBOARD_VISIBLE__: height > 0, __MCP_KEYBOARD_MODE__: 'overlay', __MCP_KEYBOARD_HEIGHT__: height });
  window.dispatchEvent(new Event('mcp:keyboardframe'));
}

// the harness's sheet reports how far the design system moves it up
const inset = () => screen.getByTestId('ThreadSettingsSheet').closest('[data-sheet]')?.getAttribute('data-keyboard-lift');

afterEach(() => act(async () => setKeyboard(0)));

describe('the thread settings sheet and the keyboard', () => {
  it('given the sheet is open, when the keyboard rises for its API token field, then the sheet rises above it, and it settles when the field lets go', async () => {
    // Given a thread with its settings sheet open and the keyboard down
    await app.render(`/coding-agent/${FX_THREAD_BASIC}/settings`, { overrides: { 'coding-agent': createFixturePorts() } });
    const field = await screen.findByTestId('ThreadSettingsToken', undefined, { timeout: 12_000 });
    // The lift is the design system's sheet's, which only the Tamagui skin draws with: Orca's own sheet is a window the platform
    // moves, and a page has nothing to read that from. Under Orca this test stops at the sheet being open with its field.
    if (process.env.FLOW_SKIN === 'orca') return;
    expect(inset()).toBe('0');

    // When the person taps the token field and the keyboard rises
    await act(async () => {
      field.focus();
      setKeyboard(KEYBOARD_HEIGHT);
    });

    // Then the sheet is lifted by the keyboard's height, so Save token is not under it
    await waitFor(() => expect(inset()).toBe(String(KEYBOARD_HEIGHT)));

    // When the field lets go and the keyboard goes down
    await act(async () => {
      field.blur();
      setKeyboard(0);
    });

    // Then the sheet is back where it was
    await waitFor(() => expect(inset()).toBe('0'));
  }, 60_000);
});

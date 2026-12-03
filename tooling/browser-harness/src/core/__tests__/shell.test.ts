import { describe, expect, it } from 'vitest';

import { DEFAULT_DEVICE_PRESET, type ShellState } from '../contracts';
import { drainKeyQueue, getStatus, sendKey, setColorScheme, setDevice, setTarget, toggleKeyboard } from '../shell';

const initial = (): ShellState => ({
  device: DEFAULT_DEVICE_PRESET,
  orientation: 'portrait',
  colorScheme: 'light',
  frame: 'screen',
  chrome: true,
  targetUrl: '',
  keyboardVisible: false,
  keyQueue: [],
  lastError: null,
});

describe('given a shell showing the default device', () => {
  it('when an unknown device is chosen, then the device stays and the error names it', () => {
    const next = setDevice(initial(), 'no-such-phone' as never);
    expect(next.device).toBe(DEFAULT_DEVICE_PRESET);
    expect(next.lastError).toBe('Unknown device: no-such-phone');
  });

  it('when a bad target URL is set, then the target stays unset and the error names the URL', () => {
    const next = setTarget(initial(), 'not a url');
    expect(next.targetUrl).toBe('');
    expect(next.lastError).toBe('Invalid URL: not a url');
  });

  it('when a valid target is set after an error, then the error clears', () => {
    const failed = setColorScheme(initial(), 'neon' as never);
    expect(setTarget(failed, 'http://localhost:8081').lastError).toBeNull();
  });

  it('when the keyboard is toggled twice, then it ends hidden again', () => {
    expect(toggleKeyboard(toggleKeyboard(initial())).keyboardVisible).toBe(false);
  });

  it('when two keys are sent and drained, then they come out in the order sent', () => {
    const queued = sendKey(sendKey(initial(), 'a'), 'b');
    const first = drainKeyQueue(queued);
    const second = drainKeyQueue(first.state);
    expect([first.key, second.key, drainKeyQueue(second.state).key]).toEqual(['a', 'b', null]);
  });

  it('when the status is read, then it carries no key queue', () => {
    expect(Object.keys(getStatus(sendKey(initial(), 'a')))).not.toContain('keyQueue');
  });
});

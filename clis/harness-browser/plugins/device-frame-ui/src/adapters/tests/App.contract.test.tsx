// @vitest-environment jsdom
import { waitUntil } from '@lib/waits';
import { afterEach, describe, expect, it, vi } from 'vitest';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = false;

type Shell = { sendKey?: unknown };
const frame = () => document.querySelector<HTMLIFrameElement>('iframe[title="App Frame"]');
const shell = () => (window as unknown as { __shell?: Shell }).__shell;

describe('the shell page', () => {
  afterEach(() => {
    document.body.innerHTML = '';
    vi.resetModules();
  });

  it('given a page URL naming a target and a device, when the shell boots, then the device frame holds an iframe on that target and the shell is registered for the daemon', async () => {
    window.history.replaceState({}, '', '/?device=iphone-15&target=http%3A%2F%2Flocalhost%3A8081');
    document.body.innerHTML = '<div id="root"></div>';

    const { mounted } = await import('../App');
    const shown = await waitUntil('the shell shows its frame and registers for the daemon', { deadlineMs: 5000 }, () => (frame() && shell() ? frame() : undefined));
    mounted?.unmount();

    expect(shown?.getAttribute('src')).toBe('http://localhost:8081');
    expect(typeof shell()?.sendKey).toBe('function');
  });
});

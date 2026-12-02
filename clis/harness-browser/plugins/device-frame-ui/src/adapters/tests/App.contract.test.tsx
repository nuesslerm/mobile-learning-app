// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = false;

const settle = () => new Promise((resolve) => setTimeout(resolve, 50));

describe('the shell page', () => {
  afterEach(() => {
    document.body.innerHTML = '';
    vi.resetModules();
  });

  it('given a page URL naming a target and a device, when the shell boots, then the device frame holds an iframe on that target and the shell is registered for the daemon', async () => {
    window.history.replaceState({}, '', '/?device=iphone-15&target=http%3A%2F%2Flocalhost%3A8081');
    document.body.innerHTML = '<div id="root"></div>';

    await import('../App');
    await settle();

    const frame = document.querySelector<HTMLIFrameElement>('iframe[title="App Frame"]');
    expect(frame?.getAttribute('src')).toBe('http://localhost:8081');
    expect(typeof (window as unknown as { __shell?: { sendKey?: unknown } }).__shell?.sendKey).toBe('function');
  });
});

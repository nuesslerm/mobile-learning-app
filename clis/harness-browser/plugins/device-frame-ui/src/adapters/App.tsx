import { DeviceFrame, KEYBOARD_HEIGHT, MockKeyboard, getDeviceSpecById, resolveKeyboardStrategy, type ScreenAnchor } from '@lib/device-frame';
import type { ShellState, ShellInstance } from '@tooling/browser-harness/contracts';
import { registerShell } from '@tooling/browser-harness/data';
import { buildShellContainer } from '@tooling/browser-harness/di';
import { useSyncExternalStore } from 'react';
import { createRoot } from 'react-dom/client';

import '@lib/device-frame/shell.css';

const IFRAME_TIMEOUT_MS = 15_000;
const ANCHOR_POLL_MS = 300;

function createStore<T>(initial: T) {
  let value = initial;
  const listeners = new Set<() => void>();
  return {
    get: () => value,
    set: (next: T) => {
      value = next;
      listeners.forEach((listener) => listener());
    },
    subscribe: (listener: () => void) => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
  };
}

const shellState = createStore<ShellState | null>(null);
let shell: ShellInstance | null = null;
let iframeEl: HTMLIFrameElement | null = null;
let anchor: ScreenAnchor | null = null;
let loadTimer: ReturnType<typeof setTimeout> | undefined;
const anchorListeners = new Set<() => void>();

const notifyAnchor = () => anchorListeners.forEach((listener) => listener());

const setIframe = (el: HTMLIFrameElement | null) => {
  iframeEl = el;
  notifyAnchor();
};

// Track the app iframe's screen rect so the keyboard lands on the device's
// screen. Where exactly depends on the platform's own strategy: Android has
// already shrunk the iframe, so the keyboard fills the strip it vacated;
// iOS has not, so the keyboard is drawn over the iframe's lower band.
function measureAnchor(): ScreenAnchor | null {
  const el = iframeEl;
  if (!el) return null;
  const device = shellState.get()?.device;
  const rect = el.getBoundingClientRect();
  const overlays = device !== undefined && resolveKeyboardStrategy(getDeviceSpecById(device)) === 'overlay';
  const top = overlays ? rect.bottom - KEYBOARD_HEIGHT : rect.bottom;
  const screen = el.closest<HTMLElement>('.mcp-screen, .mcp-custom-bezel-screen, .marvel-device .screen');
  const screenRect = screen?.getBoundingClientRect();
  const reachesBottom = screenRect !== undefined && Math.abs(screenRect.bottom - (top + KEYBOARD_HEIGHT)) < 2;
  const bottomRadius = reachesBottom && screen ? parseFloat(getComputedStyle(screen).borderBottomLeftRadius) || 0 : 0;
  return { left: rect.left, width: rect.width, top, bottomRadius };
}

// The snapshot keeps the previous object while the measure is unchanged, so a poll that finds nothing new does not render.
function readAnchor(): ScreenAnchor | null {
  const next = measureAnchor();
  const same = next === anchor || (next && anchor && next.left === anchor.left && next.width === anchor.width && next.top === anchor.top && next.bottomRadius === anchor.bottomRadius);
  if (!same) anchor = next;
  return anchor;
}

function subscribeAnchor(listener: () => void) {
  anchorListeners.add(listener);
  window.addEventListener('resize', listener);
  const interval = setInterval(listener, ANCHOR_POLL_MS);
  return () => {
    anchorListeners.delete(listener);
    window.removeEventListener('resize', listener);
    clearInterval(interval);
  };
}

function startLoadTimer() {
  clearTimeout(loadTimer);
  loadTimer = setTimeout(() => {
    const current = shellState.get();
    if (current) shellState.set({ ...current, lastError: 'App not responding' });
  }, IFRAME_TIMEOUT_MS);
}

function boot() {
  const { state: initial, shell: runtime } = buildShellContainer((next) => shellState.set(next));
  shell = runtime;
  registerShell(runtime);
  // `buildShellContainer` reads the initial device/target/orientation from
  // the URL synchronously but only reports *later* changes through the
  // `onStateChange` callback — the first render needs this explicit push,
  // or the shell never leaves the "Loading..." screen.
  shellState.set(initial);
  // a state change re-lays the frame out after React commits it, so the anchor is read on the next frame
  shellState.subscribe(() => requestAnimationFrame(notifyAnchor));
  startLoadTimer();
}

function App() {
  const state = useSyncExternalStore(shellState.subscribe, shellState.get);
  const screenAnchor = useSyncExternalStore(subscribeAnchor, readAnchor);

  if (!state) {
    return (
      <div className="shell-loading">
        <p>Loading...</p>
      </div>
    );
  }

  const handleRetry = () => {
    shellState.set({ ...state, lastError: null });
    startLoadTimer();
    if (shell && state.targetUrl) {
      shell.setTarget(state.targetUrl);
    }
  };

  const handleLoad = () => {
    clearTimeout(loadTimer);
    notifyAnchor();
  };

  return (
    <div>
      {state.lastError && (
        <div className="shell-error">
          <span>{state.lastError}</span>
          {state.lastError === 'App not responding' && (
            <button onClick={handleRetry}>Reload</button>
          )}
        </div>
      )}
      {state.targetUrl && (
        <DeviceFrame
          device={state.device}
          orientation={state.orientation}
          colorScheme={state.colorScheme}
          frame={state.frame}
          chrome={state.chrome}
          targetUrl={state.targetUrl}
          onLoad={handleLoad}
          iframeRef={setIframe}
          keyboardVisible={state.keyboardVisible}
        />
      )}
      <MockKeyboard visible={state.keyboardVisible} anchor={screenAnchor} onKey={(key) => shell?.sendKey(key)} />
    </div>
  );
}

const host = document.getElementById('root');
/** The mounted shell, so a test can unmount it once it has seen what it waits for. */
export const mounted = host ? createRoot(host) : undefined;
if (mounted) {
  boot();
  mounted.render(<App />);
}

// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { KEYBOARD_HEIGHT, MockKeyboard } from '../MockKeyboard.js';

const anchor = { left: 10, width: 300, top: 400, bottomRadius: 0 };
const sent = vi.fn();
let host: HTMLDivElement;
let root: Root;

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const mount = (visible: boolean, at: typeof anchor | null = anchor) => act(() => root.render(<MockKeyboard visible={visible} anchor={at} onKey={sent} />));
const key = (name: string) => host.querySelector<HTMLButtonElement>(`[data-mcp-key="${name}"]`)!;
const press = (name: string) => act(() => key(name).click());

describe('the mock keyboard', () => {
  beforeEach(() => {
    sent.mockClear();
    host = document.createElement('div');
    document.body.append(host);
    root = createRoot(host);
  });
  afterEach(() => {
    act(() => root.unmount());
    host.remove();
  });

  it('given it is hidden or has no screen to sit on, when rendered, then nothing is drawn', () => {
    mount(false);
    expect(host.innerHTML).toBe('');
    mount(true, null);
    expect(host.innerHTML).toBe('');
  });

  it('given it is shown, when rendered, then it sits at the anchor with the keyboard height', () => {
    mount(true);
    const board = host.querySelector<HTMLElement>('.mock-keyboard')!;

    expect([board.style.left, board.style.top, board.style.height]).toEqual(['10px', '400px', `${KEYBOARD_HEIGHT}px`]);
  });

  it('given a letter key, when pressed, then the daemon is sent that text', () => {
    mount(true);

    press('q');

    expect(sent).toHaveBeenCalledWith(JSON.stringify({ k: 'text', v: 'q' }));
  });

  it('given a gesture starts on a key and ends outside the keyboard, then it sends no text', () => {
    mount(true);

    act(() => {
      key('g').dispatchEvent(new MouseEvent('pointerdown', { bubbles: true }));
      host.dispatchEvent(new MouseEvent('pointermove', { bubbles: true }));
      host.dispatchEvent(new MouseEvent('pointerup', { bubbles: true }));
    });

    expect(sent).not.toHaveBeenCalled();
  });

  it('given shift, when a letter is pressed, then it is typed uppercase once and the next one is lowercase', () => {
    mount(true);

    press('shift');
    press('q');
    press('q');

    expect(sent.mock.calls.map(([v]) => v)).toEqual([JSON.stringify({ k: 'text', v: 'Q' }), JSON.stringify({ k: 'text', v: 'q' })]);
  });

  it('given the special keys, when pressed, then delete and return are key presses and space is a typed space', () => {
    mount(true);

    press('bksp');
    press('enter');
    press('space');

    expect(sent.mock.calls.map(([v]) => v)).toEqual([
      JSON.stringify({ k: 'press', v: 'Backspace' }),
      JSON.stringify({ k: 'press', v: 'Enter' }),
      JSON.stringify({ k: 'text', v: ' ' }),
    ]);
  });

  it('given the numbers layer, when it is chosen, then the digit keys replace the letters', () => {
    mount(true);

    press('layer-num');

    expect(key('1')).not.toBeNull();
    expect(key('q')).toBeNull();
  });

  it('given the keyboard is shown, when the page stacks anything above it, then the keyboard is a top-layer popover with the highest z-index', () => {
    act(() => root.render(<MockKeyboard visible anchor={anchor} onKey={sent} />));

    const keyboard = host.querySelector<HTMLElement>('.mock-keyboard');

    expect(keyboard?.getAttribute('popover')).toBe('manual');
    expect(keyboard?.style.zIndex).toBe('2147483647');
  });
});

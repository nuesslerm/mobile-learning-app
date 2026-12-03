import { afterEach, describe, expect, it, vi } from 'vitest';

import { readParams } from '../params';

const at = (search: string) => vi.stubGlobal('window', { location: { search } });

describe('the shell reading its page URL', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('given an empty query, when read, then the defaults apply: portrait, system scheme, screen frame, chrome on, no keyboard', () => {
    at('');

    expect(readParams()).toMatchObject({ orientation: 'portrait', colorScheme: 'system', frame: 'screen', chrome: true, targetUrl: '', keyboardVisible: false, keyQueue: [] });
  });

  it('given a query that sets each switch, when read, then each lands in the state', () => {
    at('?orientation=landscape&colorScheme=dark&chrome=0&target=http%3A%2F%2Fapp&keyboard=1');

    expect(readParams()).toMatchObject({ orientation: 'landscape', colorScheme: 'dark', chrome: false, targetUrl: 'http://app', keyboardVisible: true });
  });

  it('given values the shell does not know, when read, then they fall back to the defaults instead of passing through', () => {
    at('?device=not-a-phone&colorScheme=sepia&frame=wooden&orientation=sideways');

    const state = readParams();

    expect([state.colorScheme, state.frame, state.orientation]).toEqual(['system', 'screen', 'portrait']);
    expect(state.device).not.toBe('not-a-phone');
  });
});

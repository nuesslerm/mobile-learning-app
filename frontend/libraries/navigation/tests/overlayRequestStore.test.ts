import { describe, expect, it } from 'vitest';

import { createOverlayRequestStore } from '../src/core/overlayRequestStore';

describe('a request for an overlay that is a route of its own', () => {
  it('given a screen asked for an overlay, when the overlay route reads the channel, then it gets what was asked and nothing once it is cleared', () => {
    // Given a channel for one overlay and a screen that asks for it
    const useRequest = createOverlayRequestStore<{ threadId: string }>('test.overlay');
    useRequest.getState().request({ threadId: 't1' });

    // When the overlay route reads it, Then it holds the request
    expect(useRequest.getState().payload).toEqual({ threadId: 't1' });

    // When the overlay closes, Then nothing is left for the next one
    useRequest.getState().clear();
    expect(useRequest.getState().payload).toBeNull();
  });
});

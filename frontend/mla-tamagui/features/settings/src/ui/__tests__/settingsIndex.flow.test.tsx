import { routerHarness, screen, userEvent } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { app } from '../../__tests__/flowApp';

describe('the settings index screen', () => {
  it('given the settings route, when it mounts, then every settings page has a row', async () => {
    await app.render('/settings');

    for (const label of ['Profile', 'Appearance', 'Notifications', 'Storage', 'About']) {
      expect(screen.getByText(label)).toBeTruthy();
    }
  });

  it('given the settings index, when the About row is pressed, then the app navigates to the about page', async () => {
    const router = routerHarness();
    await app.render('/settings');

    await userEvent.click(screen.getByText('About').closest('[data-testid]') as HTMLElement);

    expect(router.lastPush()).toBe('/settings/about');
  });
});

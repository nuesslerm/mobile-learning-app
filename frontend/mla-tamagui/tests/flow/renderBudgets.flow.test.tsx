import { createFixturePorts as createCodingAgentPorts } from '@feature/coding-agent/testing';
import { createRenderProfile, flowSkin, screen, userEvent, waitFor } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { app } from './app';

// Commit counts are deterministic where wall-clock is not, so budgets count React commits. Measured 2026-12-02; raise one only with a reason.
const MOUNT_BUDGETS: { path: string; maxCommits: number }[] = [
  { path: '/settings', maxCommits: 3 },
  { path: '/settings/appearance', maxCommits: 3 },
  { path: '/tamil', maxCommits: 4 },
  { path: '/tamil/tracks', maxCommits: 3 },
  { path: '/dashboards', maxCommits: 4 },
  { path: '/dashboards/infra', maxCommits: 4 },
  { path: '/coding-agent', maxCommits: 5 },
];

const idle = () => new Promise((resolve) => setTimeout(resolve, 300));

async function mount(path: string) {
  const profile = createRenderProfile();
  const session = await app.render(path, { profile, overrides: { 'coding-agent': createCodingAgentPorts() } });
  await waitFor(() => expect(document.body.textContent?.length ?? 0).toBeGreaterThan(0));
  await idle();
  return { profile, session };
}

describe('render budgets: a route mounts in a bounded number of commits and then goes quiet', () => {
  it.each(MOUNT_BUDGETS)('given $path, when it mounts and settles, then it committed at most $maxCommits times', async ({ path, maxCommits }) => {
    const { profile } = await mount(path);

    expect(profile.mounts()).toBe(1);
    expect(profile.commits()).toBeLessThanOrEqual(maxCommits);
  });

  it.each(MOUNT_BUDGETS)('given $path settled, when nothing happens, then it commits nothing more', async ({ path }) => {
    const { profile } = await mount(path);
    profile.reset();

    await idle();

    expect(profile.commits()).toBe(0);
  });
});

describe('render budgets: an interaction re-renders a bounded amount', () => {
  it('given the settings index, when a row is pressed, then at most five commits follow', async () => {
    const { profile } = await mount('/settings');
    profile.reset();

    await userEvent.click(screen.getByText('Appearance').closest('[data-testid]') as HTMLElement);
    await idle();

    expect(profile.commits()).toBeLessThanOrEqual(5);
  });

  it.runIf(flowSkin === 'tamagui')('given Appearance, when a preset tile is pressed, then at most seven commits follow', async () => {
    const { profile } = await mount('/settings/appearance');
    profile.reset();

    await userEvent.click(screen.getByTestId('AppearanceSettingsScreen-ThemeTilePress-forest-fresh'));
    await idle();

    expect(profile.commits()).toBeLessThanOrEqual(7);
  });
});

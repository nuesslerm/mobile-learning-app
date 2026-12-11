import { appendFileSync } from 'node:fs';
import { act, waitFor } from '@testing-library/react';
import { pace } from '@lib/waits';
import { describe, expect, it } from 'vitest';

import type { FlowApp } from './flowApp';
import { startLeakProbe } from './leakProbe';
import { createRenderProfile } from './profiler';

export type RouteBudget =
  | {
      path: string;
      maxCommits: number;
      knownLeak?: string;
      outsideRoot?: string;
      /** The testID the route shows once its data is in; without it, any text counts as mounted, so a slow load commits while it should be idle. */
      ready?: string;
    }
  | { exempt: string };

type Config = {
  /** Names the describe blocks. */
  owner: string;
  app: FlowApp;
  /** The keys of an `import.meta.glob` over the routes this owner holds. */
  routeFiles: string[];
  /** The glob's prefix, stripped from each key to leave the route file's own name. */
  routesRoot: string;
  /** Whether mounting a route also mounts the owner's `_layout` (its feature root), which must then report too. Default true. */
  mountsRoot?: boolean;
  /** Route file name (no extension) to its budget: the URL to open and the most commits it may settle in. */
  budgets: Record<string, RouteBudget>;
  overrides?: Record<string, object>;
};

const routeName = (file: string, root: string): string =>
  file
    .slice(root.length)
    .replace(/\.tsx$/, '')
    .split('/')
    .filter((segment) => !/^\(.*\)$/.test(segment))
    .join('/');
const isScreen = (file: string): boolean => !/(^|\/)(_layout|\+[^/]+)\.tsx$/.test(file);
const idle = (ms = 300) => act(() => pace('the route to settle', ms));

/**
 * Every route file this owner holds needs a budget (a new one fails until it is listed), and each budgeted route must mount in
 * at most `maxCommits` React commits, commit nothing more while idle, and leave no window/document listener or interval
 * behind once unmounted. Commits are counted, not timed: a count does not flake where a duration does.
 */
export function defineRouteBudgets({ owner, app, routeFiles, routesRoot, budgets, overrides, mountsRoot = true }: Config): void {
  const hasRoot = mountsRoot && routeFiles.some((file) => routeName(file, routesRoot) === '_layout');
  const screens = routeFiles.filter(isScreen).map((file) => routeName(file, routesRoot));
  const budgeted = Object.entries(budgets).filter((entry): entry is [string, Extract<RouteBudget, { path: string }>] => 'path' in entry[1]);
  const idOf = (route: string) => `${owner}/${route}`;

  describe(`${owner}: every screen has a render budget`, () => {
    it('given the route files, when the budget table is read, then it lists exactly those and every exemption says why', () => {
      expect(Object.keys(budgets).sort()).toEqual([...screens].sort());
      for (const [route, budget] of Object.entries(budgets)) {
        if ('exempt' in budget) expect(budget.exempt.length, `${route} is exempt without a reason`).toBeGreaterThan(10);
      }
    });
  });

  describe(`${owner}: a route mounts in a bounded number of commits, goes quiet, and unmounts clean`, () => {
    async function mount(path: string, ready?: string) {
      const profile = createRenderProfile();
      const session = await app.render(path, { overrides });
      await waitFor(() => expect(document.body.textContent?.length ?? 0).toBeGreaterThan(0));
      if (ready) await waitFor(() => expect(document.querySelector(`[data-testid="${ready}"]`)).not.toBeNull(), { timeout: 5000 });
      await idle();
      return { profile, session };
    }

    it.each(budgeted)('given %s, when it mounts, settles, idles and unmounts, then it stayed in budget and left no listener or interval behind', async (route, budget) => {
      const leak = startLeakProbe();
      try {
        // the first mount may start process-wide singletons (a theme registry, a query client); only later mounts must leave nothing
        const warm = await mount(budget.path, budget.ready);
        warm.profile.stop();
        warm.session.unmount();
        await idle(50);

        const before = leak.outstanding();
        const { profile, session } = await mount(budget.path, budget.ready);
        // a route that reports no mount is not wrapped in profiledRoute
        expect(profile.mounts(idOf(route))).toBeGreaterThanOrEqual(1);
        if (hasRoot && !budget.outsideRoot) expect(profile.mounts(idOf('_layout'))).toBeGreaterThanOrEqual(1);
        const settled = profile.commits(idOf(route));
        profile.reset();
        await idle();
        const stillCommitting = profile.commits(idOf(route));
        profile.stop();
        session.unmount();
        // cleanup that runs late under a loaded full suite is not a leak: wait for it, and fail only if it never comes
        let after = leak.outstanding();
        for (let waited = 0; waited < 1500 && (after.listeners > before.listeners || after.intervals > before.intervals); waited += 50) {
          await idle(50);
          after = leak.outstanding();
        }

        expect(settled).toBeLessThanOrEqual(budget.maxCommits);
        expect(stillCommitting).toBe(0);
        const reportPath = process.env.WF_REACT_BUDGETS_REPORT;
        if (reportPath) {
          appendFileSync(
            reportPath,
            `${JSON.stringify({
              screen: idOf(route),
              path: budget.path,
              interaction: 'mount',
              commits: settled,
              maxCommits: budget.maxCommits,
            })}\n`,
          );
        }
        if (!budget.knownLeak) {
          expect(after.listeners).toBeLessThanOrEqual(before.listeners);
          expect(after.intervals).toBeLessThanOrEqual(before.intervals);
        }
      } finally {
        leak.stop();
      }
    });
  });
}

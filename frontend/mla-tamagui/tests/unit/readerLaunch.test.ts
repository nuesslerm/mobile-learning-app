import { expect, it } from 'vitest';
import { launchDestination } from '../../lib/launch';

it.each([
  ['/', undefined, 'exp://localhost:8173/--/reader', '/reader'],
  ['/', '/reader', 'exp://localhost:8173/--/leetcode/two-sum?source=library', '/leetcode/two-sum?source=library'],
  ['/reader', '/reader', 'exp://u.expo.dev/p/group/g/--/coding-agent/thread-1', '/coding-agent/thread-1'],
  ['/reader', '/reader', 'exp://u.expo.dev/p/group/g/--/reader', undefined],
  ['/', '/reader', 'exp://u.expo.dev/p/group/g', '/reader'],
  ['/', '/reader', null, '/reader'],
  ['/', '/', 'exp://localhost:8173/--/?runId=case', undefined],
  ['/', undefined, 'https://example.org/--/reader', undefined],
  ['/', undefined, 'exp://localhost:8173/--//bad.host', undefined],
  ['/', undefined, 'exp://localhost:8173/--/https://bad.host', undefined],
  ['/', undefined, 'exp://localhost:8173/?next=/--/reader', undefined],
  ['/leetcode/two-sum', '/reader', 'exp://localhost:8173/--/reader', undefined],
] as const)('Given the router opened %s with default %s, when native startup supplies %s, then recover only an unhandled internal screen', (current, baked, url, expected) => {
  expect(launchDestination(current, baked, url)).toBe(expected);
});

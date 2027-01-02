// @vitest-environment jsdom
import { afterEach, expect, it, vi } from 'vitest';
import { loadInteractionMap } from './page';

const resource = new URL('https://site.test/interaction-map/map.json');
const map = { schema: 'fuzzer-interaction-map/1', routes: [{ route: '/', source: 'app/index.tsx', dynamic: false }], interactions: [], graph: { nodes: [], edges: [] } };
const replays = { schema: 'fuzzer-replay-links/1', paths: [], actions: {}, previews: ['a'.repeat(64), 'not-a-hash'] };

function serve(files: Record<string, unknown>) {
  vi.stubGlobal('fetch', async (input: string | URL | Request) => {
    const file = files[new URL(input instanceof Request ? input.url : input).pathname];
    return file === undefined ? new Response('', { status: 404 }) : new Response(JSON.stringify(file));
  });
}

afterEach(() => vi.unstubAllGlobals());

it('Given a site with the map and its replays, when the page loads, then both are read from beside the page', async () => {
  serve({ '/interaction-map/map.json': map, '/interaction-map/replay-evidence.json': replays });

  const load = await loadInteractionMap(resource);

  expect(load.map?.routes.map((route) => route.path)).toEqual(['/']);
  expect(load.replays?.previews).toEqual(['a'.repeat(64)]);
  expect([load.error, load.observed, load.observedError]).toEqual([undefined, undefined, undefined]);
});

it('Given a site without the map, when the page loads, then it says that the graph could not be loaded', async () => {
  serve({});

  expect((await loadInteractionMap(resource)).error).toBe('The graph could not be loaded (HTTP 404).');
});

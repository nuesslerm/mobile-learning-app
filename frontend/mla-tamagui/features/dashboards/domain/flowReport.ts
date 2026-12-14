import { z } from 'zod';

const digest = z.string().regex(/^[a-f0-9]{64}$/);
const index = z.number().int().nonnegative();

export const flowCatalogSchema = z.object({
  fixtures: z.array(z.object({ id: index, name: z.string(), area: z.string(), theme: z.string() })).nonempty(),
});
export type FlowCatalog = z.infer<typeof flowCatalogSchema>;

const screen = z.object({
  name: z.string(),
  fingerprint: digest,
  preview: digest.nullable(),
  route: z.string().nullable(),
  platform: z.string(),
  visible: index.nullable(),
  actions: index,
  overlays: z.array(z.string()),
  landmarks: z.array(z.string()),
  fields: z.array(z.string()),
  match: z.boolean(),
  parts: z.tuple([digest, digest, digest]).nullable(),
});

export const flowFixtureSchema = z.object({
  start: index,
  screens: z.array(screen).nonempty(),
  edges: z.array(z.tuple([index, z.string(), index])),
  paths: z.array(z.tuple([z.boolean(), index, z.array(index)])),
}).refine(({ start, screens, edges, paths }) =>
  start < screens.length &&
  edges.every(([source, , target]) => source < screens.length && target < screens.length) &&
  paths.every(([, destination, steps]) => destination < screens.length && steps.every((step) => step < edges.length))
);

export type FlowFixture = z.infer<typeof flowFixtureSchema>;
export type FlowScreen = z.infer<typeof screen>;
export const FLOW_REPORT_URL = 'https://nuesslerm.github.io/mobile-learning-app/dfs-crawl/';

export function flowFingerprintChanges(source: FlowScreen, target: FlowScreen): string[] {
  if (source.fingerprint === target.fingerprint || !source.parts || !target.parts) return [];
  return ['Screen identity', 'Visible hierarchy', 'Offered actions'].filter((_, position) => source.parts?.[position] !== target.parts?.[position]);
}
